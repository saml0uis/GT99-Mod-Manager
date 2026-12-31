use super::*;

/// A one-layer bank: header 0x40, one sample of 3 frames (flags 0, 6, 3).
fn bank() -> Vec<u8> {
    let mut b = vec![0u8; 0x40];
    b[..4].copy_from_slice(b"ENGN");
    b[0x10..0x14].copy_from_slice(&48u32.to_le_bytes());
    b[0x14..0x18].copy_from_slice(&0x40u32.to_le_bytes());
    b[0x18] = 1;
    b[0x1C] = 0x30;
    b[0x30..0x32].copy_from_slice(&3000u16.to_le_bytes());
    b[0x34..0x36].copy_from_slice(&i16::MAX.to_le_bytes());
    b[0x36..0x38].copy_from_slice(&0x3FFFi16.to_le_bytes());
    b[0x38..0x3C].copy_from_slice(&4096u32.to_le_bytes());
    for f in [0u8, 6, 3] {
        let mut fr = [0u8; 16];
        fr[1] = f;
        b.extend_from_slice(&fr);
    }
    b
}

#[test]
fn reads_gt2s_layout() {
    let (h, l) = from_engn(&bank()).unwrap();
    assert_eq!(h, 0x40);
    assert_eq!(
        l,
        vec![EngineLayer {
            ref_rpm: 3000,
            lo_rpm: 0,
            hi_rpm: i16::MAX,
            volume: 0x3FFF,
            pitch: 4096,
            offset: 0,
            loop_start: 1,
            frames: 3,
        }]
    );
    assert!(from_engn(&bank()[..0x48]).is_err(), "cut before the loop end");
    assert!(from_engn(b"ENGX").is_err());
}

#[test]
fn reads_an_inst_tone_as_a_one_shot() {
    // header 0x60, sample base 0x1000, two tones (20 bytes each from 0x20): tone 1 starts 16 bytes in, root key
    // 60, lowest key 72 (an octave up), level 0x3000; frames 0, 0, 1 (end, no repeat)
    let mut b = vec![0u8; 0x60];
    b[..4].copy_from_slice(b"INST");
    b[0x0C..0x10].copy_from_slice(&0x1000u32.to_le_bytes());
    b[0x14..0x18].copy_from_slice(&0x60u32.to_le_bytes());
    b[0x18] = 2;
    b[0x1C] = 0x20;
    let t = 0x20 + 20;
    b[t..t + 2].copy_from_slice(&((0x1000u16 + 16) / 8).to_le_bytes());
    b[t + 2..t + 4].copy_from_slice(&0x3000i16.to_le_bytes());
    b[t + 4..t + 6].copy_from_slice(&(60u16 * 256).to_le_bytes());
    b[t + 0xC] = 72;
    for f in [0u8, 0, 0, 1] {
        let mut fr = [0u8; 16];
        fr[1] = f;
        b.extend_from_slice(&fr);
    }
    let src = BankSource {
        part: "p".into(),
        file: 3,
        offset: 0,
        data: 0,
    };
    let e = from_inst(&b, 1, EffectRole::BlowOff, src).unwrap();
    assert_eq!((e.offset, e.frames, e.loop_start), (16, 3, None));
    assert_eq!(
        (e.pitch, e.volume, e.source.data, e.source.file),
        (8192, 0x3000, 0x60, 3)
    );
    assert!(from_inst(&b, 2, EffectRole::BlowOff, e.source.clone()).is_err());
}

#[test]
fn folder_names() {
    assert_eq!(bank_name("sound/engine/21609"), Some((21609, BankRole::Engine)));
    assert_eq!(bank_name("GT4.VOL/sound/turbo3/00001"), Some((1, BankRole::Turbo3)));
    assert_eq!(bank_name("sound/normal0/10014"), Some((10014, BankRole::Normal0)));
    assert_eq!(bank_name("sound/rn_01.es"), None);
    assert_eq!(bank_name("sound/engine/0001"), None);
}

#[test]
fn ids_and_roles() {
    assert_eq!(id("gt2", 10014), "gt2-engine-10014");
    assert_eq!(id("gt4", 1), "gt4-engine-00001");
    assert_eq!(BankRole::exhaust(0), BankRole::Normal0);
    assert_eq!(BankRole::exhaust(4), BankRole::Turbo0);
    assert_eq!(BankRole::exhaust(7), BankRole::Turbo3);
    assert_eq!(BankRole::exhaust(200), BankRole::Turbo3);
}
