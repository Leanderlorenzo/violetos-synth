use super::*;
#[test]
fn addresses() {
    assert!(address("10.0.2.2").is_some());
    assert!(address("192.168.2.17").is_some());
    assert!(address("8.8.8.8").is_none());
    assert!(address("../").is_none());
}
#[test]
fn setup_screen() {
    let mut c = Canvas::new(720, 1600);
    let f = Fonts::faceplate();
    setup(&mut c, &f, "192.168.1.18", "", "", false);
    assert!(c.px[1330 * 720 + 190] == INK);
}
#[test]
fn local_play() {
    if std::env::var("VIOLET_LINK_TEST").is_err() {
        return;
    }
    let debug = std::env::var("VIOLET_LINK_TEST").unwrap();
    let keyfile = format!("{debug}/{ID}.key");
    let conn = Link::connect(
        Ipv4Addr::LOCALHOST,
        std::fs::read_to_string(&keyfile).unwrap_or_default(),
    );
    let mut c = Canvas::new(720, 1600);
    let mut frames = 0;
    let mut pcm = 0;
    let mut start = None;
    let mut event = 0;
    let scenario: &[(u128, u16, u16, u8)] = match ID {
        "mad-max" => &[
            (700, 362, 1470, 1),
            (800, 362, 1470, 3),
            (1600, 590, 970, 1),
            (2800, 590, 970, 3),
        ],
        "mulholland-d" => &[
            (700, 130, 1100, 1),
            (1500, 130, 1100, 3),
            (1800, 570, 1160, 1),
            (2680, 570, 1160, 3),
        ],
        "synth" => &[
            (200, 344, 699, 1),
            (290, 344, 699, 3),
            (1300, 97, 1245, 1),
            (2020, 97, 1245, 3),
            (2300, 300, 1224, 1),
            (3300, 300, 1224, 3),
        ],
        "sketch" => &[
            (420, 88, 433, 1),
            (510, 150, 520, 2),
            (620, 292, 632, 2),
            (710, 396, 588, 2),
            (820, 451, 551, 2),
            (950, 542, 492, 3),
        ],
        _ => &[(350, 360, 1470, 1), (460, 360, 1470, 3)],
    };
    let mut first = vec![];
    let mut changed = false;
    let mut cam = false;
    let mut ack = false;
    let mut sent = 0;
    let mut scanned = false;
    let mut elapsed = 0;
    while elapsed < 3900 {
        let (k, p) = conn.rx.recv_timeout(Duration::from_secs(25)).unwrap();
        match k {
            b'P' => {
                println!("match {}", String::from_utf8_lossy(&p));
                conn.send(b'Y', vec![])
            }
            b'K' => std::fs::write(&keyfile, p).unwrap(),
            b'F' => {
                media::frame(&mut c, &p).unwrap();
                conn.send(b'A', vec![]);
                frames += 1;
                if frames == 1 {
                    start = Some(Instant::now());
                    first = p.clone();
                    std::fs::write(format!("{debug}/{ID}-start.jpg"), &p).unwrap();
                }
                changed |= first != p;
                if elapsed > 3000 {
                    std::fs::write(format!("{debug}/{ID}.jpg"), &p).unwrap();
                }
            }
            b'C' => {
                cam = true;
                ack = true
            }
            b'c' => ack = true,
            b'D' => {
                scanned = cam;
                cam = false
            }
            b'E' => panic!("Link failed: {}", String::from_utf8_lossy(&p)),
            b'S' => {
                if p.iter().any(|x| *x != 0) {
                    pcm += p.len()
                }
            }
            _ => {}
        }
        if let Some(t) = start {
            elapsed = t.elapsed().as_millis()
        }
        if cam && ack && elapsed > sent + 95 {
            conn.send(b'C', cereal());
            sent = elapsed;
            ack = false
        }
        while event < scenario.len() && elapsed >= scenario[event].0 {
            let (_, x, y, kind) = scenario[event];
            let mut b = vec![kind, 0];
            b.extend(x.to_be_bytes());
            b.extend(y.to_be_bytes());
            conn.send(b'T', b);
            event += 1;
        }
    }
    println!("{ID}: {frames} frames · {pcm} audio bytes");
    assert!(changed && frames >= 3);
    if ID == "scanner" {
        assert!(scanned, "Scanner never finished reading the barcode")
    }
    if matches!(ID, "synth" | "mad-max" | "mulholland-d") {
        assert!(pcm > 0)
    }
}

// The original Scanner ships product data for 0099482490133. Feed that
// EAN-13 through the same greyscale camera transport as a real device.
fn cereal() -> Vec<u8> {
    let odd = [
        "0001101", "0011001", "0010011", "0111101", "0100011", "0110001", "0101111", "0111011",
        "0110111", "0001011",
    ];
    let mut pattern = String::from("101");
    for i in [0, 9, 9, 4, 8, 2] {
        pattern.push_str(odd[i])
    }
    pattern.push_str("01010");
    for i in [4, 9, 0, 1, 3, 3] {
        pattern.extend(odd[i].chars().map(|c| if c == '1' { '0' } else { '1' }))
    }
    pattern.push_str("101");
    let mut img = vec![255; 4 + 540 * 960];
    img[0..2].copy_from_slice(&540u16.to_be_bytes());
    img[2..4].copy_from_slice(&960u16.to_be_bytes());
    for y in 385..575 {
        for (x, b) in pattern.bytes().enumerate() {
            let off = 4 + y * 540 + 80 + x * 4;
            if b == b'1' {
                img[off..off + 4].fill(0)
            }
        }
    }
    img
}
