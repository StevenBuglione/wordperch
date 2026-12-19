use std::fmt::Write as _;

const K: [u32; 64] = [
    0x428a_2f98,
    0x7137_4491,
    0xb5c0_fbcf,
    0xe9b5_dba5,
    0x3956_c25b,
    0x59f1_11f1,
    0x923f_82a4,
    0xab1c_5ed5,
    0xd807_aa98,
    0x1283_5b01,
    0x2431_85be,
    0x550c_7dc3,
    0x72be_5d74,
    0x80de_b1fe,
    0x9bdc_06a7,
    0xc19b_f174,
    0xe49b_69c1,
    0xefbe_4786,
    0x0fc1_9dc6,
    0x240c_a1cc,
    0x2de9_2c6f,
    0x4a74_84aa,
    0x5cb0_a9dc,
    0x76f9_88da,
    0x983e_5152,
    0xa831_c66d,
    0xb003_27c8,
    0xbf59_7fc7,
    0xc6e0_0bf3,
    0xd5a7_9147,
    0x06ca_6351,
    0x1429_2967,
    0x27b7_0a85,
    0x2e1b_2138,
    0x4d2c_6dfc,
    0x5338_0d13,
    0x650a_7354,
    0x766a_0abb,
    0x81c2_c92e,
    0x9272_2c85,
    0xa2bf_e8a1,
    0xa81a_664b,
    0xc24b_8b70,
    0xc76c_51a3,
    0xd192_e819,
    0xd699_0624,
    0xf40e_3585,
    0x106a_a070,
    0x19a4_c116,
    0x1e37_6c08,
    0x2748_774c,
    0x34b0_bcb5,
    0x391c_0cb3,
    0x4ed8_aa4a,
    0x5b9c_ca4f,
    0x682e_6ff3,
    0x748f_82ee,
    0x78a5_636f,
    0x84c8_7814,
    0x8cc7_0208,
    0x90be_fffa,
    0xa450_6ceb,
    0xbef9_a3f7,
    0xc671_78f2,
];

const START: [u32; 8] = [
    0x6a09_e667,
    0xbb67_ae85,
    0x3c6e_f372,
    0xa54f_f53a,
    0x510e_527f,
    0x9b05_688c,
    0x1f83_d9ab,
    0x5be0_cd19,
];

pub fn hex(data: &[u8]) -> String {
    let mut digest = Sha256::new();
    digest.update(data);
    digest.hex()
}

#[derive(Clone, Debug)]
pub struct Sha256 {
    state: [u32; 8],
    block: [u8; 64],
    used: usize,
    total: u64,
}

impl Default for Sha256 {
    fn default() -> Self {
        Self::new()
    }
}

impl Sha256 {
    pub fn new() -> Self {
        Self {
            state: START,
            block: [0; 64],
            used: 0,
            total: 0,
        }
    }

    pub fn update(&mut self, mut data: &[u8]) {
        self.total = self.total.wrapping_add(u64::try_from(data.len()).unwrap_or(u64::MAX));
        while !data.is_empty() {
            let free = self.block.get_mut(self.used..).unwrap_or_default();
            let take = free.len().min(data.len());
            let (head, rest) = data.split_at_checked(take).unwrap_or((data, &[]));
            free.iter_mut().zip(head).for_each(|(slot, byte)| *slot = *byte);
            self.used += take;
            data = rest;
            if self.used == 64 {
                let block = self.block;
                self.compress(&block);
                self.used = 0;
            }
        }
    }

    pub fn hex(mut self) -> String {
        let bits = self.total.wrapping_mul(8);
        self.update(&[0x80]);
        while self.used != 56 {
            self.update(&[0]);
        }
        self.update(&bits.to_be_bytes());
        self.state.iter().fold(String::with_capacity(64), |mut out, word| {
            let _ = write!(out, "{word:08x}");
            out
        })
    }

    fn compress(&mut self, block: &[u8; 64]) {
        let mut schedule = [0u32; 64];
        for (word, bytes) in schedule.iter_mut().zip(block.as_chunks::<4>().0) {
            *word = u32::from_be_bytes(*bytes);
        }
        for start in 0..48 {
            if let Some([w16, w15, .., w7, _, _, _, _, w2, _, out]) = schedule.get_mut(start..=start + 16) {
                let s0 = w15.rotate_right(7) ^ w15.rotate_right(18) ^ (*w15 >> 3);
                let s1 = w2.rotate_right(17) ^ w2.rotate_right(19) ^ (*w2 >> 10);
                *out = w16.wrapping_add(s0).wrapping_add(*w7).wrapping_add(s1);
            }
        }
        let worked = K.iter().zip(schedule).fold(self.state, |working, (constant, word)| {
            round(working, constant.wrapping_add(word))
        });
        for (word, add) in self.state.iter_mut().zip(worked) {
            *word = word.wrapping_add(add);
        }
    }
}

fn round(working: [u32; 8], add: u32) -> [u32; 8] {
    let [va, vb, vc, vd, ve, vf, vg, vh] = working;
    let t1 = vh
        .wrapping_add(ve.rotate_right(6) ^ ve.rotate_right(11) ^ ve.rotate_right(25))
        .wrapping_add((ve & vf) ^ (!ve & vg))
        .wrapping_add(add);
    let t2 = (va.rotate_right(2) ^ va.rotate_right(13) ^ va.rotate_right(22))
        .wrapping_add((va & vb) ^ (va & vc) ^ (vb & vc));
    [t1.wrapping_add(t2), va, vb, vc, vd.wrapping_add(t1), ve, vf, vg]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digests_match_the_published_vectors() {
        assert_eq!(
            hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let long = b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
        assert_eq!(
            hex(long),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        let mut pieces = Sha256::new();
        for piece in long.chunks(7) {
            pieces.update(piece);
        }
        assert_eq!(pieces.hex(), hex(long));
    }
}
