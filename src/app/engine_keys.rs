//! Bevy physical keys to the engine's DirectInput key codes.
//!
//! Host integration: the inverse of winit 0.30.13's Windows table
//! `scancode_to_physicalkey`, with `0xE0`-prefixed scan codes as `0x80 | code`
//! (the DIK numbering the game's key names use, e.g. `0xC8` UPARROW).
use bevy::input::keyboard::KeyCode;

pub fn engine_key(key: KeyCode) -> Option<u32> {
    Some(match key {
        KeyCode::Backquote => 0x29,          // scan 0x0029
        KeyCode::Backslash => 0x2b,          // scan 0x002b
        KeyCode::Backspace => 0x0e,          // scan 0x000e
        KeyCode::BracketLeft => 0x1a,        // scan 0x001a
        KeyCode::BracketRight => 0x1b,       // scan 0x001b
        KeyCode::Comma => 0x33,              // scan 0x0033
        KeyCode::Digit0 => 0x0b,             // scan 0x000b
        KeyCode::Digit1 => 0x02,             // scan 0x0002
        KeyCode::Digit2 => 0x03,             // scan 0x0003
        KeyCode::Digit3 => 0x04,             // scan 0x0004
        KeyCode::Digit4 => 0x05,             // scan 0x0005
        KeyCode::Digit5 => 0x06,             // scan 0x0006
        KeyCode::Digit6 => 0x07,             // scan 0x0007
        KeyCode::Digit7 => 0x08,             // scan 0x0008
        KeyCode::Digit8 => 0x09,             // scan 0x0009
        KeyCode::Digit9 => 0x0a,             // scan 0x000a
        KeyCode::Equal => 0x0d,              // scan 0x000d
        KeyCode::IntlBackslash => 0x56,      // scan 0x0056
        KeyCode::IntlRo => 0x73,             // scan 0x0073
        KeyCode::IntlYen => 0x7d,            // scan 0x007d
        KeyCode::KeyA => 0x1e,               // scan 0x001e
        KeyCode::KeyB => 0x30,               // scan 0x0030
        KeyCode::KeyC => 0x2e,               // scan 0x002e
        KeyCode::KeyD => 0x20,               // scan 0x0020
        KeyCode::KeyE => 0x12,               // scan 0x0012
        KeyCode::KeyF => 0x21,               // scan 0x0021
        KeyCode::KeyG => 0x22,               // scan 0x0022
        KeyCode::KeyH => 0x23,               // scan 0x0023
        KeyCode::KeyI => 0x17,               // scan 0x0017
        KeyCode::KeyJ => 0x24,               // scan 0x0024
        KeyCode::KeyK => 0x25,               // scan 0x0025
        KeyCode::KeyL => 0x26,               // scan 0x0026
        KeyCode::KeyM => 0x32,               // scan 0x0032
        KeyCode::KeyN => 0x31,               // scan 0x0031
        KeyCode::KeyO => 0x18,               // scan 0x0018
        KeyCode::KeyP => 0x19,               // scan 0x0019
        KeyCode::KeyQ => 0x10,               // scan 0x0010
        KeyCode::KeyR => 0x13,               // scan 0x0013
        KeyCode::KeyS => 0x1f,               // scan 0x001f
        KeyCode::KeyT => 0x14,               // scan 0x0014
        KeyCode::KeyU => 0x16,               // scan 0x0016
        KeyCode::KeyV => 0x2f,               // scan 0x002f
        KeyCode::KeyW => 0x11,               // scan 0x0011
        KeyCode::KeyX => 0x2d,               // scan 0x002d
        KeyCode::KeyY => 0x15,               // scan 0x0015
        KeyCode::KeyZ => 0x2c,               // scan 0x002c
        KeyCode::Minus => 0x0c,              // scan 0x000c
        KeyCode::Period => 0x34,             // scan 0x0034
        KeyCode::Quote => 0x28,              // scan 0x0028
        KeyCode::Semicolon => 0x27,          // scan 0x0027
        KeyCode::Slash => 0x35,              // scan 0x0035
        KeyCode::AltLeft => 0x38,            // scan 0x0038
        KeyCode::AltRight => 0xb8,           // scan 0xe038
        KeyCode::CapsLock => 0x3a,           // scan 0x003a
        KeyCode::ContextMenu => 0xdd,        // scan 0xe05d
        KeyCode::ControlLeft => 0x1d,        // scan 0x001d
        KeyCode::ControlRight => 0x9d,       // scan 0xe01d
        KeyCode::Enter => 0x1c,              // scan 0x001c
        KeyCode::SuperLeft => 0xdb,          // scan 0xe05b
        KeyCode::SuperRight => 0xdc,         // scan 0xe05c
        KeyCode::ShiftLeft => 0x2a,          // scan 0x002a
        KeyCode::ShiftRight => 0x36,         // scan 0x0036
        KeyCode::Space => 0x39,              // scan 0x0039
        KeyCode::Tab => 0x0f,                // scan 0x000f
        KeyCode::Convert => 0x79,            // scan 0x0079
        KeyCode::Lang1 => 0x72,              // scan 0x0072
        KeyCode::Lang2 => 0x71,              // scan 0x0071
        KeyCode::KanaMode => 0x70,           // scan 0x0070
        KeyCode::NonConvert => 0x7b,         // scan 0x007b
        KeyCode::Delete => 0xd3,             // scan 0xe053
        KeyCode::End => 0xcf,                // scan 0xe04f
        KeyCode::Home => 0xc7,               // scan 0xe047
        KeyCode::Insert => 0xd2,             // scan 0xe052
        KeyCode::PageDown => 0xd1,           // scan 0xe051
        KeyCode::PageUp => 0xc9,             // scan 0xe049
        KeyCode::ArrowDown => 0xd0,          // scan 0xe050
        KeyCode::ArrowLeft => 0xcb,          // scan 0xe04b
        KeyCode::ArrowRight => 0xcd,         // scan 0xe04d
        KeyCode::ArrowUp => 0xc8,            // scan 0xe048
        KeyCode::NumLock => 0xc5,            // scan 0xe045
        KeyCode::Numpad0 => 0x52,            // scan 0x0052
        KeyCode::Numpad1 => 0x4f,            // scan 0x004f
        KeyCode::Numpad2 => 0x50,            // scan 0x0050
        KeyCode::Numpad3 => 0x51,            // scan 0x0051
        KeyCode::Numpad4 => 0x4b,            // scan 0x004b
        KeyCode::Numpad5 => 0x4c,            // scan 0x004c
        KeyCode::Numpad6 => 0x4d,            // scan 0x004d
        KeyCode::Numpad7 => 0x47,            // scan 0x0047
        KeyCode::Numpad8 => 0x48,            // scan 0x0048
        KeyCode::Numpad9 => 0x49,            // scan 0x0049
        KeyCode::NumpadAdd => 0x4e,          // scan 0x004e
        KeyCode::NumpadComma => 0x7e,        // scan 0x007e
        KeyCode::NumpadDecimal => 0x53,      // scan 0x0053
        KeyCode::NumpadDivide => 0xb5,       // scan 0xe035
        KeyCode::NumpadEnter => 0x9c,        // scan 0xe01c
        KeyCode::NumpadEqual => 0x59,        // scan 0x0059
        KeyCode::NumpadMultiply => 0x37,     // scan 0x0037
        KeyCode::NumpadSubtract => 0x4a,     // scan 0x004a
        KeyCode::Escape => 0x01,             // scan 0x0001
        KeyCode::F1 => 0x3b,                 // scan 0x003b
        KeyCode::F2 => 0x3c,                 // scan 0x003c
        KeyCode::F3 => 0x3d,                 // scan 0x003d
        KeyCode::F4 => 0x3e,                 // scan 0x003e
        KeyCode::F5 => 0x3f,                 // scan 0x003f
        KeyCode::F6 => 0x40,                 // scan 0x0040
        KeyCode::F7 => 0x41,                 // scan 0x0041
        KeyCode::F8 => 0x42,                 // scan 0x0042
        KeyCode::F9 => 0x43,                 // scan 0x0043
        KeyCode::F10 => 0x44,                // scan 0x0044
        KeyCode::F11 => 0x57,                // scan 0x0057
        KeyCode::F12 => 0x58,                // scan 0x0058
        KeyCode::F13 => 0x64,                // scan 0x0064
        KeyCode::F14 => 0x65,                // scan 0x0065
        KeyCode::F15 => 0x66,                // scan 0x0066
        KeyCode::F16 => 0x67,                // scan 0x0067
        KeyCode::F17 => 0x68,                // scan 0x0068
        KeyCode::F18 => 0x69,                // scan 0x0069
        KeyCode::F19 => 0x6a,                // scan 0x006a
        KeyCode::F20 => 0x6b,                // scan 0x006b
        KeyCode::F21 => 0x6c,                // scan 0x006c
        KeyCode::F22 => 0x6d,                // scan 0x006d
        KeyCode::F23 => 0x6e,                // scan 0x006e
        KeyCode::F24 => 0x76,                // scan 0x0076
        KeyCode::PrintScreen => 0xb7,        // scan 0xe037
        KeyCode::ScrollLock => 0x46,         // scan 0x0046
        KeyCode::Pause => 0x45,              // scan 0x0045
        KeyCode::BrowserBack => 0xea,        // scan 0xe06a
        KeyCode::BrowserFavorites => 0xe6,   // scan 0xe066
        KeyCode::BrowserForward => 0xe9,     // scan 0xe069
        KeyCode::BrowserHome => 0xb2,        // scan 0xe032
        KeyCode::BrowserRefresh => 0xe7,     // scan 0xe067
        KeyCode::BrowserSearch => 0xe5,      // scan 0xe065
        KeyCode::BrowserStop => 0xe8,        // scan 0xe068
        KeyCode::LaunchApp1 => 0xeb,         // scan 0xe06b
        KeyCode::LaunchApp2 => 0xa1,         // scan 0xe021
        KeyCode::LaunchMail => 0xec,         // scan 0xe06c
        KeyCode::MediaPlayPause => 0xa2,     // scan 0xe022
        KeyCode::MediaSelect => 0xed,        // scan 0xe06d
        KeyCode::MediaStop => 0xa4,          // scan 0xe024
        KeyCode::MediaTrackNext => 0x99,     // scan 0xe019
        KeyCode::MediaTrackPrevious => 0x90, // scan 0xe010
        KeyCode::Power => 0xde,              // scan 0xe05e
        KeyCode::AudioVolumeDown => 0xae,    // scan 0xe02e
        KeyCode::AudioVolumeMute => 0xa0,    // scan 0xe020
        KeyCode::AudioVolumeUp => 0xb0,      // scan 0xe030
        _ => return None,
    })
}

/// Host controller buttons to the same engine keys used by configured bindings.
/// Touchpad contacts need the platform's real contact mapping; Other is not guessed.
pub fn gamepad_key(button: bevy::input::gamepad::GamepadButton) -> Option<u32> {
    use bevy::input::gamepad::GamepadButton;
    Some(match button {
        GamepadButton::Select => 0xeb,
        GamepadButton::Start => 0xec,
        GamepadButton::DPadUp => 0xed,
        GamepadButton::DPadDown => 0xee,
        GamepadButton::DPadLeft => 0xef,
        GamepadButton::DPadRight => 0xf0,
        GamepadButton::South => 0xf1,
        GamepadButton::East => 0xf2,
        GamepadButton::West => 0xf3,
        GamepadButton::North => 0xf4,
        GamepadButton::LeftTrigger => 0xf5,
        GamepadButton::RightTrigger => 0xf6,
        GamepadButton::LeftTrigger2 => 0xfa,
        GamepadButton::RightTrigger2 => 0xfb,
        GamepadButton::LeftThumb => 0xfc,
        GamepadButton::RightThumb => 0xfd,
        _ => return None,
    })
}
