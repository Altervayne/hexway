//! The effect graph the compositor blurs with, described by objects of our
//! own: each names a built-in Direct2D effect, its properties and its source.
//! Every value is fixed when the graph is compiled.

// -- Windows Imports --
use windows::Foundation::{IPropertyValue, PropertyValue};
use windows::Graphics::Effects::{
    IGraphicsEffect, IGraphicsEffect_Impl, IGraphicsEffectSource, IGraphicsEffectSource_Impl,
};
use windows::Win32::Foundation::{E_BOUNDS, E_INVALIDARG, E_POINTER};
use windows::Win32::Graphics::Direct2D::{CLSID_D2D1GaussianBlur, CLSID_D2D1Saturation};
use windows::Win32::System::WinRT::Graphics::Direct2D::{
    GRAPHICS_EFFECT_PROPERTY_MAPPING, GRAPHICS_EFFECT_PROPERTY_MAPPING_DIRECT, IGraphicsEffectD2D1Interop,
    IGraphicsEffectD2D1Interop_Impl,
};
use windows::core::{GUID, HSTRING, Interface, PCWSTR, Result, implement};

// -- Crate Imports --
use super::plate::PixelBlur;

/// `D2D1_GAUSSIANBLUR_OPTIMIZATION_BALANCED` and `D2D1_BORDER_MODE_HARD`,
/// under which the edge pixels repeat.
const BALANCED: u32 = 1;
const HARD_BORDER: u32 = 1;

enum Value {
    Number(f32),
    Choice(u32),
}

/// One effect of the graph. Its properties are in the order Direct2D numbers
/// them.
#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
struct Effect {
    id: GUID,
    name: &'static str,
    properties: Vec<(&'static str, Value)>,
    source: IGraphicsEffectSource,
}

impl IGraphicsEffectSource_Impl for Effect_Impl {}

impl IGraphicsEffect_Impl for Effect_Impl {
    fn Name(&self) -> Result<HSTRING> {
        Ok(self.name.into())
    }

    fn SetName(&self, _name: &HSTRING) -> Result<()> {
        Ok(())
    }
}

impl IGraphicsEffectD2D1Interop_Impl for Effect_Impl {
    fn GetEffectId(&self) -> Result<GUID> {
        Ok(self.id)
    }

    fn GetNamedPropertyMapping(
        &self,
        name: &PCWSTR,
        index: *mut u32,
        mapping: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING,
    ) -> Result<()> {
        if name.is_null() || index.is_null() || mapping.is_null() {
            return Err(E_POINTER.into());
        }
        // SAFETY: the compositor passes a terminated string.
        let wanted = unsafe { name.to_string() }.map_err(|_| E_INVALIDARG)?;
        let place = self.properties.iter().position(|(name, _)| *name == wanted).ok_or(E_INVALIDARG)?;
        // SAFETY: two out pointers of the caller's, checked above.
        unsafe {
            *index = place as u32;
            *mapping = GRAPHICS_EFFECT_PROPERTY_MAPPING_DIRECT;
        }
        Ok(())
    }

    fn GetPropertyCount(&self) -> Result<u32> {
        Ok(self.properties.len() as u32)
    }

    fn GetProperty(&self, index: u32) -> Result<IPropertyValue> {
        let (_, value) = self.properties.get(index as usize).ok_or(E_BOUNDS)?;
        match value {
            Value::Number(number) => PropertyValue::CreateSingle(*number)?,
            Value::Choice(choice) => PropertyValue::CreateUInt32(*choice)?,
        }
        .cast()
    }

    fn GetSource(&self, index: u32) -> Result<IGraphicsEffectSource> {
        if index == 0 { Ok(self.source.clone()) } else { Err(E_BOUNDS.into()) }
    }

    fn GetSourceCount(&self) -> Result<u32> {
        Ok(1)
    }
}

/// `source` under `blur`.
pub(super) fn blurred(source: IGraphicsEffectSource, blur: PixelBlur) -> Result<IGraphicsEffect> {
    let soft: IGraphicsEffect = Effect {
        id: CLSID_D2D1GaussianBlur,
        name: "Blur",
        properties: vec![
            ("BlurAmount", Value::Number(blur.deviation)),
            ("Optimization", Value::Choice(BALANCED)),
            ("BorderMode", Value::Choice(HARD_BORDER)),
        ],
        source,
    }
    .into();
    Ok(Effect {
        id: CLSID_D2D1Saturation,
        name: "Saturation",
        properties: vec![("Saturation", Value::Number(blur.saturation))],
        source: soft.cast()?,
    }
    .into())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Effect, Value, blurred};
    use crate::render::RenderDevice;
    use crate::render::glass::plate::{GlassBlur, PixelBlur};
    use windows::Graphics::Effects::{IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectSource_Impl};
    use windows::Win32::Graphics::Direct2D::{CLSID_D2D1GaussianBlur, CLSID_D2D1Saturation, D2D1_PROPERTY_TYPE_FLOAT};
    use windows::Win32::System::WinRT::Graphics::Direct2D::{
        GRAPHICS_EFFECT_PROPERTY_MAPPING, GRAPHICS_EFFECT_PROPERTY_MAPPING_DIRECT, IGraphicsEffectD2D1Interop,
    };
    use windows::core::{GUID, Interface, implement, w};

    #[implement(IGraphicsEffectSource)]
    struct Backdrop;

    impl IGraphicsEffectSource_Impl for Backdrop_Impl {}

    #[test]
    fn the_saturation_is_applied_to_the_blur_of_the_backdrop() {
        let backdrop: IGraphicsEffectSource = Backdrop.into();
        let graph = blurred(backdrop.clone(), PixelBlur { deviation: 45.0, saturation: 1.25 }).expect("a graph");
        let saturation: IGraphicsEffectD2D1Interop = graph.cast().expect("a Direct2D effect");
        // SAFETY: calls on objects of this test, with out pointers to locals.
        unsafe {
            assert_eq!(saturation.GetEffectId().expect("an id"), CLSID_D2D1Saturation);
            assert_eq!(saturation.GetProperty(0).and_then(|value| value.GetSingle()).expect("a number"), 1.25);
            assert!(saturation.GetProperty(1).is_err() && saturation.GetSource(1).is_err());
            let blur: IGraphicsEffectD2D1Interop = saturation.GetSource(0).and_then(|source| source.cast()).expect("a blur");
            assert_eq!(blur.GetEffectId().expect("an id"), CLSID_D2D1GaussianBlur);
            // As Direct2D numbers a Gaussian blur's properties.
            assert_eq!(blur.GetPropertyCount().expect("a count"), 3);
            assert_eq!(blur.GetProperty(0).and_then(|value| value.GetSingle()).expect("a number"), 45.0);
            assert_eq!(blur.GetProperty(1).and_then(|value| value.GetUInt32()).expect("a choice"), 1, "balanced");
            assert_eq!(blur.GetProperty(2).and_then(|value| value.GetUInt32()).expect("a choice"), 1, "hard border");
            assert_eq!(blur.GetSource(0).expect("a source"), backdrop);
        }
    }

    #[test]
    fn direct2d_takes_every_value_a_blur_may_hold() {
        let blur = |deviation, saturation| GlassBlur { deviation, saturation }.at(96);
        let device = RenderDevice::new().expect("a render device");
        for blur in [blur(-9.0, -9.0), blur(9_999.0, 9_999.0)] {
            // SAFETY: effects of this test's device context, set by value.
            unsafe {
                let gaussian = device.device_context().CreateEffect(&CLSID_D2D1GaussianBlur).expect("a blur");
                gaussian.SetValue(0, D2D1_PROPERTY_TYPE_FLOAT, &blur.deviation.to_ne_bytes()).expect("its deviation");
                let saturation = device.device_context().CreateEffect(&CLSID_D2D1Saturation).expect("a saturation");
                saturation.SetValue(0, D2D1_PROPERTY_TYPE_FLOAT, &blur.saturation.to_ne_bytes()).expect("its amount");
                let mut kept = [0; 4];
                saturation.GetValue(0, D2D1_PROPERTY_TYPE_FLOAT, &mut kept).expect("what it took");
                assert_eq!(f32::from_ne_bytes(kept), blur.saturation);
            }
        }
    }

    #[test]
    fn a_property_is_found_by_its_name_and_an_unknown_one_is_refused() {
        let effect: IGraphicsEffect = Effect {
            id: GUID::zeroed(),
            name: "Test",
            properties: vec![("First", Value::Number(1.0)), ("Second", Value::Choice(2))],
            source: Backdrop.into(),
        }
        .into();
        let effect: IGraphicsEffectD2D1Interop = effect.cast().expect("a Direct2D effect");
        let (mut index, mut mapping) = (9, GRAPHICS_EFFECT_PROPERTY_MAPPING::default());
        // SAFETY: calls on an object of this test, with out pointers to locals.
        unsafe {
            effect.GetNamedPropertyMapping(w!("Second"), &mut index, &mut mapping).expect("found");
            assert!(effect.GetNamedPropertyMapping(w!("Third"), &mut index, &mut mapping).is_err());
        }
        assert_eq!((index, mapping), (1, GRAPHICS_EFFECT_PROPERTY_MAPPING_DIRECT));
    }
}
