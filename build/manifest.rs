//! The application manifest both programs carry: they run as whoever starts
//! them, never asking for administrator rights, and declare Windows 10 and
//! 11. No DPI setting: Hexway sets its own awareness at startup and treats
//! that call failing as fatal, which a manifest's setting would make it.

/// The manifest's text.
pub const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
    </application>
  </compatibility>
</assembly>
"#;

/// The manifest's id: the one Windows reads for a program.
pub const MANIFEST_ID: u16 = 1;
