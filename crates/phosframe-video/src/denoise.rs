//! Background noise reduction with classic spectral gating (no neural network):
//! STFT (Hann 1024 / hop 256) → noise profile from the quietest frames → per-bin soft gate → overlap-add.

use rustfft::{FftPlanner, num_complex::Complex32};

const N: usize = 1024;
const HOP: usize = 256;

fn hann() -> Vec<f32> {
    (0..N)
        .map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / N as f32).cos())
        .collect()
}

/// Denoises one mono channel. `strength` 0..1 scales how much noise is removed.
///
/// The spectrum of a frame is computed again when it is needed instead of keeping all of them:
/// memory stays a few frames instead of growing with the recording (10 minutes held ~880 MiB per
/// channel), and the result is the same.
pub fn denoise_mono(x: &[f32], strength: f32) -> Vec<f32> {
    if x.len() < N * 2 {
        return x.to_vec();
    }
    let win = hann();
    let mut planner = FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(N);
    let ifft = planner.plan_fft_inverse(N);
    let frames = (x.len() - N) / HOP + 1;
    let mut buf = vec![Complex32::default(); N];
    let spectrum = |f: usize, buf: &mut Vec<Complex32>| {
        for (i, c) in buf.iter_mut().enumerate() {
            *c = Complex32::new(x[f * HOP + i] * win[i], 0.0);
        }
        fft.process(buf);
    };
    // energy of every frame
    let mut energy: Vec<f32> = Vec::with_capacity(frames);
    for f in 0..frames {
        spectrum(f, &mut buf);
        energy.push(buf.iter().map(|c| c.norm_sqr()).sum());
    }
    // noise profile: mean magnitude over the quietest 10 % of frames
    let mut order: Vec<usize> = (0..frames).collect();
    order.sort_by(|a, b| energy[*a].total_cmp(&energy[*b]));
    let quiet = &order[..(frames / 10).max(1)];
    let mut noise = vec![0f32; N];
    for &f in quiet {
        spectrum(f, &mut buf);
        for (k, c) in buf.iter().enumerate() {
            noise[k] += c.norm() / quiet.len() as f32;
        }
    }
    let over = 1.5 + 2.5 * strength.clamp(0.0, 1.0);
    let floor = 0.08;
    let mut out = vec![0f32; x.len()];
    let mut norm = vec![0f32; x.len()];
    for f in 0..frames {
        spectrum(f, &mut buf);
        for (k, c) in buf.iter_mut().enumerate() {
            let mag = c.norm();
            let gain = if mag > 0.0 {
                ((mag - over * noise[k]) / mag).max(floor)
            } else {
                floor
            };
            *c *= gain;
        }
        ifft.process(&mut buf);
        for i in 0..N {
            out[f * HOP + i] += buf[i].re / N as f32 * win[i];
            norm[f * HOP + i] += win[i] * win[i];
        }
    }
    for i in 0..x.len() {
        if norm[i] > 1e-6 {
            out[i] /= norm[i];
        } else {
            out[i] = x[i];
        }
    }
    out
}

/// Interleaved stereo i16 in/out.
pub fn denoise_stereo(pcm: &[i16], strength: f32) -> Vec<i16> {
    let l: Vec<f32> = pcm.iter().step_by(2).map(|s| *s as f32 / 32768.0).collect();
    let r: Vec<f32> = pcm
        .iter()
        .skip(1)
        .step_by(2)
        .map(|s| *s as f32 / 32768.0)
        .collect();
    let (l, r) = (denoise_mono(&l, strength), denoise_mono(&r, strength));
    l.iter()
        .zip(&r)
        .flat_map(|(a, b)| {
            [
                (a.clamp(-1.0, 1.0) * 32767.0) as i16,
                (b.clamp(-1.0, 1.0) * 32767.0) as i16,
            ]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noise(n: usize, seed: &mut u32) -> Vec<f32> {
        (0..n)
            .map(|_| {
                *seed ^= *seed << 13;
                *seed ^= *seed >> 17;
                *seed ^= *seed << 5;
                (*seed as f32 / u32::MAX as f32 - 0.5) * 0.1
            })
            .collect()
    }

    /// The previous implementation (all spectra in memory), to compare against.
    fn denoise_mono_all_spectra(x: &[f32], strength: f32) -> Vec<f32> {
        if x.len() < N * 2 {
            return x.to_vec();
        }
        let win = hann();
        let mut planner = FftPlanner::<f32>::new();
        let fft = planner.plan_fft_forward(N);
        let ifft = planner.plan_fft_inverse(N);
        let frames = (x.len() - N) / HOP + 1;
        // spectra of all frames
        let mut spec: Vec<Vec<Complex32>> = Vec::with_capacity(frames);
        let mut energy: Vec<f32> = Vec::with_capacity(frames);
        for f in 0..frames {
            let mut buf: Vec<Complex32> = (0..N)
                .map(|i| Complex32::new(x[f * HOP + i] * win[i], 0.0))
                .collect();
            fft.process(&mut buf);
            energy.push(buf.iter().map(|c| c.norm_sqr()).sum());
            spec.push(buf);
        }
        // noise profile: mean magnitude over the quietest 10 % of frames
        let mut order: Vec<usize> = (0..frames).collect();
        order.sort_by(|a, b| energy[*a].total_cmp(&energy[*b]));
        let quiet = &order[..(frames / 10).max(1)];
        let mut noise = vec![0f32; N];
        for &f in quiet {
            for (k, c) in spec[f].iter().enumerate() {
                noise[k] += c.norm() / quiet.len() as f32;
            }
        }
        let over = 1.5 + 2.5 * strength.clamp(0.0, 1.0);
        let floor = 0.08;
        let mut out = vec![0f32; x.len()];
        let mut norm = vec![0f32; x.len()];
        for (f, buf) in spec.iter_mut().enumerate() {
            for (k, c) in buf.iter_mut().enumerate() {
                let mag = c.norm();
                let gain = if mag > 0.0 {
                    ((mag - over * noise[k]) / mag).max(floor)
                } else {
                    floor
                };
                *c *= gain;
            }
            ifft.process(buf);
            for i in 0..N {
                out[f * HOP + i] += buf[i].re / N as f32 * win[i];
                norm[f * HOP + i] += win[i] * win[i];
            }
        }
        for i in 0..x.len() {
            if norm[i] > 1e-6 {
                out[i] /= norm[i];
            } else {
                out[i] = x[i];
            }
        }
        out
    }

    #[test]
    fn same_result_as_with_all_spectra_in_memory() {
        let mut seed = 99u32;
        let x: Vec<f32> = noise(48_000 * 3 + 517, &mut seed)
            .iter()
            .enumerate()
            .map(|(i, n)| n + 0.2 * (i as f32 * 0.05).sin() * ((i / 9000) % 2) as f32)
            .collect();
        for strength in [0.0, 0.4, 1.0] {
            assert!(denoise_mono(&x, strength) == denoise_mono_all_spectra(&x, strength));
        }
    }

    #[test]
    fn hiss_is_reduced_and_tone_kept() {
        let sr = 48_000.0;
        let n = 48_000 * 2;
        let mut seed = 12345u32;
        let hiss = noise(n, &mut seed);
        // tone only in the second half: the first half is the noise-only part the profile learns from
        let tone: Vec<f32> = (0..n)
            .map(|i| {
                if i > n / 2 {
                    0.3 * (2.0 * std::f32::consts::PI * 440.0 * i as f32 / sr).sin()
                } else {
                    0.0
                }
            })
            .collect();
        let x: Vec<f32> = tone.iter().zip(&hiss).map(|(a, b)| a + b).collect();
        let y = denoise_mono(&x, 0.7);
        let rms = |v: &[f32]| (v.iter().map(|s| s * s).sum::<f32>() / v.len() as f32).sqrt();
        let noise_before = rms(&x[2000..n / 2 - 2000]);
        let noise_after = rms(&y[2000..n / 2 - 2000]);
        assert!(
            noise_after < noise_before * 0.35,
            "noise {noise_before} → {noise_after}"
        );
        let tone_err: Vec<f32> = y[n / 2 + 4000..n - 4000]
            .iter()
            .zip(&tone[n / 2 + 4000..n - 4000])
            .map(|(a, b)| a - b)
            .collect();
        let tone_rms = rms(&tone[n / 2 + 4000..n - 4000]);
        assert!(
            rms(&tone_err) < tone_rms * 0.3,
            "tone preserved: err {} vs {}",
            rms(&tone_err),
            tone_rms
        );
    }
}
