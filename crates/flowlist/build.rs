//! Windows resources: the application icon and version information.
//!
//! GPUI's build script already embeds the DPI/manifest resources. This one adds
//! the icon Explorer and the taskbar read, plus the FileVersion/ProductVersion
//! properties that Settings > Apps shows. Every other platform skips it, so
//! macOS and Linux builds are unchanged.

use std::env;
use std::path::PathBuf;

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let icon = manifest_dir.join("../../assets/icons/Flowlist.ico");
    let icon = icon
        .canonicalize()
        .unwrap_or_else(|error| panic!("cannot find {}: {error}", icon.display()));

    let version = env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let mut parts = version
        .split('.')
        .map(|part| part.parse::<u16>().unwrap_or(0));
    let major = parts.next().unwrap_or(0);
    let minor = parts.next().unwrap_or(0);
    let patch = parts.next().unwrap_or(0);

    let description = env::var("CARGO_PKG_DESCRIPTION").unwrap_or_default();
    let license = env::var("CARGO_PKG_LICENSE").unwrap_or_default();
    let repository = env::var("CARGO_PKG_REPOSITORY").unwrap_or_default();

    // Keep the generated file out of the source tree. RC.EXE and windres both
    // accept forward slashes, so a Windows path needs no escaping here.
    let rc = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR")).join("flowlist.rc");
    let icon = icon.display().to_string().replace('\\', "/");
    let resource = format!(
        r#"1 ICON "{icon}"

1 VERSIONINFO
FILEVERSION {major},{minor},{patch},0
PRODUCTVERSION {major},{minor},{patch},0
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "CompanyName", "Flowlist"
      VALUE "FileDescription", "{description}"
      VALUE "FileVersion", "{version}"
      VALUE "InternalName", "flowlist"
      VALUE "LegalCopyright", "{license} licensed"
      VALUE "OriginalFilename", "flowlist.exe"
      VALUE "ProductName", "Flowlist"
      VALUE "ProductVersion", "{version}"
      VALUE "Repository", "{repository}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
    );
    if let Err(error) = std::fs::write(&rc, resource) {
        panic!("cannot write {}: {error}", rc.display());
    }

    println!("cargo:rerun-if-changed={}", rc.display());
    println!("cargo:rerun-if-changed=../../assets/icons/Flowlist.ico");
    // GPUI supplies the application manifest; this resource only carries the
    // icon and version block, so a manifest is optional here.
    embed_resource::compile(&rc, embed_resource::NONE)
        .manifest_optional()
        .expect("cannot embed the Windows icon and version resources");
}
