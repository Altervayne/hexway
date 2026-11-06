//! An `.ico` file as the resources a program carries: each image its own
//! `RT_ICON`, numbered on from the images before it, and one
//! `RT_GROUP_ICON` listing them, whose entries are the file's directory
//! entries with the image's resource id in place of its offset. Groups are
//! numbered from 1 in the program's order: the first is the one Explorer,
//! the Start menu and the Installed apps entry show, and a shortcut names
//! a later one by its position.

// -- Crate Imports --
use super::resource_file::{RT_GROUP_ICON, RT_ICON, Resource};

/// The resources for the icon file `ico` as the program's group `group_id`,
/// its images numbered from `first_image_id`, or why it cannot be read.
pub fn icon_resources(ico: &[u8], group_id: u16, first_image_id: u16) -> Result<Vec<Resource>, String> {
    let word = |at: usize| ico.get(at..at + 2).map(|bytes| u16::from_le_bytes([bytes[0], bytes[1]]));
    let double = |at: usize| {
        ico.get(at..at + 4)
            .map(|bytes| u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    };
    if word(0) != Some(0) || word(2) != Some(1) {
        return Err("not an icon file".to_owned());
    }
    let count = word(4).ok_or("no image count")?;
    if count == 0 {
        return Err("an icon file with no image".to_owned());
    }
    let mut group = Vec::new();
    group.extend_from_slice(&0u16.to_le_bytes());
    group.extend_from_slice(&1u16.to_le_bytes());
    group.extend_from_slice(&count.to_le_bytes());
    let mut resources = Vec::new();
    for index in 0..usize::from(count) {
        let entry = 6 + index * 16;
        let head = ico.get(entry..entry + 12).ok_or("a directory entry is cut short")?;
        let size = double(entry + 8).ok_or("a directory entry is cut short")? as usize;
        let offset = double(entry + 12).ok_or("a directory entry is cut short")? as usize;
        let image = ico.get(offset..offset + size).ok_or("an image runs past the file's end")?;
        let id = first_image_id + index as u16;
        // Width, height, colours, reserved, planes, bits and size, as the
        // file has them, then the id.
        group.extend_from_slice(head);
        group.extend_from_slice(&id.to_le_bytes());
        resources.push(Resource { kind: RT_ICON, id, data: image.to_vec() });
    }
    resources.push(Resource { kind: RT_GROUP_ICON, id: group_id, data: group });
    Ok(resources)
}
