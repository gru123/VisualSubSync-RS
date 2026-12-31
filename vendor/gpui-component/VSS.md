VisualSubSync RS uses gpui-component 1.0.0 from crates.io under the included Apache-2.0 license.
The source archive SHA-256 is 9f7120d6584a1008974c4cd47085dc7e3a418db22dc499fa2fac062961300339.

The local patch in src/menu/popup_menu.rs exposes menu rectangles collected during deferred prepaint.
The MPV child window uses them to let GPUI draw menus above video. When upgrading, check the popup
prepaint hook and run the menu UI tests. Upstream integration tests and their manifest entries
are omitted. A trailing blank line in the proto highlighting query was trimmed.
