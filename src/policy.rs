// Identification and localized model selection. The car's make stays with GTA.
pub const TEMPESTA: u64 = 0xC5DFEB180225A12A;
pub const POLICE_SOUND: u32 = 0xE98F6CA0;
pub const VALIANT_PRESET: u32 = 0x1F500350;
pub const VALIANT_PART: u32 = 0xF9B66459;
// 1A685B97 was written by early versions before checking the language.
// It must stay recognizable for repair, even when it cannot be displayed.
pub const LEGACY_LABEL: u32 = 0x1A685B97;
pub const VALIANT_LABEL: u32 = 0x57A501E7;
pub const VALIANT_LABELS: [u32; 3] = [VALIANT_LABEL, 0xF7377A50, LEGACY_LABEL];
// The registered car has reported both preset values after delivery.
// Neither identifies a Valiant on its own.
pub const REGISTERED_PRESET: u32 = 0xC88C943D;
pub const MODIFIED_PRESET: u32 = 0x33A36A69;
pub const MODEL_NAME: u32 = 0x1044926F;
pub const MODEL_NAMES: [u32; 4] = [MODEL_NAME, 0x30261540, 0x5F3A5BE2, 0xD5909937];

pub fn is_valiant(model: u64, preset: u32, part: bool, sound: u32, trim: [u32; 2]) -> bool {
    model == TEMPESTA
        && (preset == VALIANT_PRESET || part || (sound == POLICE_SOUND && trim == VALIANT_TRIM))
}

fn default_name(stock: u32) -> bool {
    MODEL_NAMES.contains(&stock)
}

// Only replace a default Tempesta label on a positively identified live car.
pub fn live_label(stock: u32, matching: bool, label: u32) -> u32 {
    if matching && assign_name(stock, 0, label) {
        label
    } else {
        stock
    }
}

// The original preset may be missing on cars registered as the base item.
// A nonzero serial observed on a verified Valiant identifies that row.
pub fn valid_serial(serial: u32) -> bool {
    serial != 0 && serial != u32::MAX
}
pub fn matches_row(preset: u32, serial: u32, observed: u32) -> bool {
    preset == VALIANT_PRESET
        || (matches!(preset, 0 | REGISTERED_PRESET | MODIFIED_PRESET)
            && valid_serial(serial)
            && serial == observed)
}

// Preserve both words of player-chosen names. A previous version may have
// written a Valiant label that is unavailable in the active localization.
pub fn assign_name(first: u32, second: u32, label: u32) -> bool {
    second == 0
        && first != label
        && (first == 0 || default_name(first) || VALIANT_LABELS.contains(&first))
        && VALIANT_LABELS.contains(&label)
}

// The script vehicle data starts after the managed object's 8-byte header.
// Read the eight words from f0C through f28. Only write the first name word.
pub fn label_copy(fields: &mut [u32; 8], observed: u32, label: u32) -> bool {
    if !matches_row(fields[7], fields[0], observed) {
        return false;
    }
    // A previous delivery may already have saved the missing label. During
    // language startup keep the ordinary model fallback in the script copy.
    let fallback = label == 0 && fields[1] == LEGACY_LABEL && fields[2] == 0;
    if !fallback && !assign_name(fields[1], fields[2], label) {
        return false;
    }
    fields[1] = label;
    true
}

pub const VALIANT_TRIM: [u32; 2] = [0xECEABCD5, 0x37691CAD];
