use super::*;

fn one(name: &str) -> Vec<u8> {
    write(&[(name.to_string(), b"{}".to_vec())]).unwrap()
}

fn directory(z: &[u8]) -> usize {
    (0..z.len() - 4).find(|&i| z[i..i + 4] == [0x50, 0x4B, 0x01, 0x02]).unwrap()
}

#[test]
fn what_is_written_reads_back() {
    let files = vec![("mod.txt".to_string(), b"gtl-mod 1\n".to_vec()), ("cars/a/t 1.png".to_string(), vec![7u8; 3000]), ("empty".to_string(), Vec::new())];
    let z = write(&files).unwrap();
    assert_eq!(write(&files).unwrap(), z);
    let got = read(&z, 10, 1 << 20).unwrap();
    assert_eq!(got.len(), 3);
    for (n, b) in &files {
        assert_eq!(got.get(n), Some(b));
    }
    // a deflate member, as another zip program writes it
    let packed = miniz_oxide::deflate::compress_to_vec(&[7u8; 3000], 6);
    let mut z = write(&[("a".to_string(), packed.clone())]).unwrap();
    let cd = directory(&z);
    for at in [8usize, cd + 10] {
        z[at] = 8;
    }
    for at in [22usize, cd + 24] {
        z[at..at + 4].copy_from_slice(&3000u32.to_le_bytes());
    }
    let crc = crc32(&[7u8; 3000]).to_le_bytes();
    for at in [14usize, cd + 16] {
        z[at..at + 4].copy_from_slice(&crc);
    }
    assert_eq!(read(&z, 10, 1 << 20).unwrap().get("a"), Some(&vec![7u8; 3000]));
    // what it states is checked before it is unpacked, and what it unpacks to against what it states
    assert!(read(&z, 10, 2999).unwrap_err().contains("unpacks to over"));
    // one member over the most a file may be is named, with that limit (never the total's number)
    let mut big = z.clone();
    big[cd + 24..cd + 28].copy_from_slice(&(300u32 << 20).to_le_bytes());
    assert_eq!(read(&big, 10, 1 << 40).unwrap_err(), "a: over 256 MB. Get the file again.");
    let one = member(&mut std::io::Cursor::new(&big), big.len() as u64, "b", 100).unwrap_err();
    assert_eq!(one, "a: over 256 MB. Get the file again.");
    z[cd + 24..cd + 28].copy_from_slice(&100u32.to_le_bytes());
    assert!(read(&z, 10, 1 << 20).unwrap_err().contains("damaged"));
}

#[test]
fn a_strangers_file_is_refused_whole() {
    for name in ["../mod.txt", "/mod.txt", "a\\b", "c:/x", "a/../../b", "a//b", "con\u{1}"] {
        let why = read(&one(name), 10, 1 << 20).unwrap_err();
        assert!(why.contains("leads out") || why.contains("cannot have"), "{name}: {why}");
    }
    // locked
    let mut z = one("mod.txt");
    let cd = directory(&z);
    z[cd + 8] |= 1;
    assert!(read(&z, 10, 1 << 20).unwrap_err().contains("password"));
    // a link
    let mut z = one("mod.txt");
    let cd = directory(&z);
    z[cd + 5] = 3;
    z[cd + 38..cd + 42].copy_from_slice(&(0o120_777u32 << 16).to_le_bytes());
    assert!(read(&z, 10, 1 << 20).unwrap_err().contains("link"));
    // damaged, twice, too many, and no zip at all
    let mut z = one("mod.txt");
    z[30 + 7] = b'x';
    assert!(read(&z, 10, 1 << 20).unwrap_err().contains("damaged"));
    let z = write(&[("a".to_string(), vec![1]), ("a".to_string(), vec![1])]).unwrap();
    assert!(read(&z, 10, 1 << 20).unwrap_err().contains("twice"));
    assert!(read(&z, 1, 1 << 20).unwrap_err().contains("at most 1"));
    assert!(read(b"hello", 10, 1 << 20).is_err() && read(&[], 10, 1 << 20).is_err());
    let one_of = |z: &[u8], name: &str, max: u64| member(&mut std::io::Cursor::new(z), z.len() as u64, name, max);
    assert!(one_of(b"hello", "a", 10).is_err() && one_of(&[], "a", 10).is_err());
    // every cut and every flipped byte of a good file is an answer, never a stop
    let z = write(&[("mod.txt".to_string(), b"gtl-mod 1\n".to_vec()), ("b".to_string(), vec![9; 40])]).unwrap();
    assert_eq!(one_of(&z, "b", 40), Ok(Some(vec![9; 40])));
    assert_eq!(one_of(&z, "mod.txt", 100), Ok(Some(b"gtl-mod 1\n".to_vec())));
    assert!(one_of(&z, "c", 100) == Ok(None) && one_of(&z, "b", 39).is_err());
    for n in 0..z.len() {
        let _ = read(&z[..n], 10, 1 << 20);
        let _ = one_of(&z[..n], "b", 100);
        let mut bad = z.clone();
        bad[n] ^= 0xFF;
        let _ = read(&bad, 10, 1 << 20);
        let _ = one_of(&bad, "b", 100);
    }
}
