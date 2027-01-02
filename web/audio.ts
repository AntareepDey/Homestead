// Audio (Web Audio): recorded CC0 loops and one-shots (web/assets/sfx, sources in CREDITS.txt) for the machines,
// the dog, digging and the weather, steered by the HUD (engines bog down under load, the jet follows pressure, the
// dog is placed where he is). Procedural voices fill in for material tones, impacts, the radio, and until the
// recordings have loaded. Subtitles for meaningful sounds.
import { av } from "./assets";
type Vol = { master: number; effects: number; ambience: number; music: number };

export function makeAudio(getVol: () => Vol, subtitle: (s: string) => void) {
  let ac: AudioContext | null = null;
  let noise: AudioBuffer;
  const bus: Record<string, GainNode> = {};
  // continuous voices
  let spray!: { f: BiquadFilterNode; g: GainNode };
  let motor!: { o: OscillatorNode; o2: OscillatorNode; f: BiquadFilterNode; g: GainNode };
  let whine!: { o: OscillatorNode; g: GainNode };
  let hiss!: { f: BiquadFilterNode; g: GainNode };
  let wind!: { f: BiquadFilterNode; g: GainNode };
  let rain!: { f: BiquadFilterNode; g: GainNode };
  let crickets!: { o: OscillatorNode; lfo: OscillatorNode; g: GainNode };
  let radio: { g: GainNode; timer: number; ch: number } | null = null;
  // ---------- recorded sounds ----------
  const buf: Record<string, AudioBuffer> = {};
  const LOOPS = ["washer", "jet", "hose", "mower_p", "mower_e", "reel", "rider", "trimmer", "blower", "chainsaw", "hedge", "scrape", "rake", "rain", "wind", "birds", "crickets"];
  const AMB = new Set(["rain", "wind", "birds", "crickets"]);
  // one-shot banks: several takes per file, start times in seconds (the last entry is the end); 0.25 s gaps
  const BANKS: Record<string, number[]> = { bark: [0, 0.85, 1.6, 2.38], bark2: [0, 0.77, 1.54], spade: [0, 0.83, 1.64, 2.48], spade2: [0, 0.8, 1.61, 2.39], pull: [0, 1.15, 2.15, 3.1], start: [0, 3.15], scoop: [0, 0.92, 1.82, 2.73], throw: [0, 1.1], split: [0, 0.85, 1.69, 2.52], saw: [0, 1.45, 2.9] };
  const voice: Record<string, { s: AudioBufferSourceNode; g: GainNode }> = {};
  const seenAt: Record<string, number> = {};
  let H: any = {};
  async function load(name: string) {
    const r = await fetch(av(`assets/sfx/${name}.ogg`));
    if (!r.ok) return;
    buf[name] = await ac!.decodeAudioData(await r.arrayBuffer());
    if (LOOPS.includes(name)) {
      const s = ac!.createBufferSource();
      s.buffer = buf[name];
      s.loop = true;
      const g = ac!.createGain();
      g.gain.value = 0;
      s.connect(g).connect(AMB.has(name) ? bus.ambience : bus.effects);
      s.start(0, Math.random() * buf[name].duration); // machines don't all start on the same note
      voice[name] = { s, g };
    }
  }
  /** Play one random take from a bank; `pan` −1..1. Returns false if it hasn't loaded yet. */
  function sample(bank: string, vol: number, rate = 1, pan = 0) {
    const b = buf[bank], o = BANKS[bank];
    if (!ac || !b || !o) return false;
    const k = Math.floor(Math.random() * (o.length - 1));
    const s = ac.createBufferSource();
    s.buffer = b;
    s.playbackRate.value = rate * (0.94 + Math.random() * 0.12);
    const g = ac.createGain();
    g.gain.value = vol;
    const p = ac.createStereoPanner();
    p.pan.value = Math.max(-1, Math.min(1, pan));
    s.connect(g).connect(p).connect(bus.effects);
    s.start(ac.currentTime, o[k], o[k + 1] - o[k] - 0.2);
    return true;
  }
  /** Volume and pan for a sound at (x, z), from the player's position and heading in the HUD. */
  function place(x: number, z: number): [number, number] {
    const [px, pz, yaw] = H.pos ?? [x, z, 0];
    const dx = x - px, dz = z - pz, d = Math.hypot(dx, dz);
    const pan = d > 0.5 ? (dx * -Math.sin(yaw) + dz * Math.cos(yaw)) / d : 0;
    return [1 / (1 + d / 4), pan * 0.8];
  }

  function noiseSrc() {
    const s = ac!.createBufferSource();
    s.buffer = noise;
    s.loop = true;
    s.start();
    return s;
  }
  function filtered(type: BiquadFilterType, hz: number, q: number, out: GainNode) {
    const f = ac!.createBiquadFilter();
    f.type = type;
    f.frequency.value = hz;
    f.Q.value = q;
    const g = ac!.createGain();
    g.gain.value = 0;
    noiseSrc().connect(f).connect(g).connect(out);
    return { f, g };
  }
  function init() {
    if (ac) return;
    ac = new AudioContext();
    noise = ac.createBuffer(1, ac.sampleRate * 2, ac.sampleRate);
    const d = noise.getChannelData(0);
    for (let i = 0; i < d.length; i++) d[i] = Math.random() * 2 - 1;
    for (const k of ["effects", "ambience", "music"]) {
      bus[k] = ac.createGain();
      bus[k].connect(ac.destination);
    }
    spray = filtered("bandpass", 1500, 0.7, bus.effects);
    hiss = filtered("highpass", 2500, 0.5, bus.effects);
    const mo = ac.createOscillator();
    mo.type = "sawtooth";
    const mo2 = ac.createOscillator();
    mo2.type = "square";
    const mf = ac.createBiquadFilter();
    mf.type = "lowpass";
    mf.frequency.value = 500;
    const mg = ac.createGain();
    mg.gain.value = 0;
    mo.connect(mf);
    mo2.connect(mf);
    mf.connect(mg).connect(bus.effects);
    mo.start();
    mo2.start();
    motor = { o: mo, o2: mo2, f: mf, g: mg };
    const wo = ac.createOscillator();
    wo.type = "triangle";
    const wg = ac.createGain();
    wg.gain.value = 0;
    wo.connect(wg).connect(bus.effects);
    wo.start();
    whine = { o: wo, g: wg };
    wind = filtered("lowpass", 400, 0.3, bus.ambience);
    rain = filtered("bandpass", 3000, 0.4, bus.ambience);
    const co = ac.createOscillator();
    co.frequency.value = 4400;
    const lfo = ac.createOscillator();
    lfo.frequency.value = 28;
    const lg = ac.createGain();
    lg.gain.value = 0.5;
    const cg = ac.createGain();
    cg.gain.value = 0;
    const am = ac.createGain();
    am.gain.value = 0.5;
    lfo.connect(lg).connect(am.gain);
    co.connect(am).connect(cg).connect(bus.ambience);
    co.start();
    lfo.start();
    crickets = { o: co, lfo, g: cg };
    for (const n of [...LOOPS, ...Object.keys(BANKS)]) load(n).catch(() => {});
  }

  // ---------- one-shots ----------
  function blip(freq: number, dur: number, type: OscillatorType, vol: number, glide = 0) {
    if (!ac) return;
    const t = ac.currentTime;
    const o = ac.createOscillator();
    o.type = type;
    o.frequency.setValueAtTime(freq, t);
    if (glide) o.frequency.exponentialRampToValueAtTime(Math.max(20, freq * glide), t + dur);
    const g = ac.createGain();
    g.gain.setValueAtTime(vol, t);
    g.gain.exponentialRampToValueAtTime(0.0005, t + dur);
    o.connect(g).connect(bus.effects);
    o.start(t);
    o.stop(t + dur + 0.02);
  }
  function thump(hz: number, dur: number, vol: number) {
    if (!ac) return;
    const t = ac.currentTime;
    const s = ac.createBufferSource();
    s.buffer = noise;
    const f = ac.createBiquadFilter();
    f.type = "lowpass";
    f.frequency.value = hz;
    const g = ac.createGain();
    g.gain.setValueAtTime(vol, t);
    g.gain.exponentialRampToValueAtTime(0.0005, t + dur);
    s.connect(f).connect(g).connect(bus.effects);
    s.start(t, Math.random());
    s.stop(t + dur + 0.02);
  }
  // modal "clink": a few inharmonic partials decaying (stone), a ring (metal tin), a dull thud (wet clay)
  function modal(partials: number[], dur: number, vol: number) {
    partials.forEach((p, k) => blip(p, dur / (1 + k * 0.5), "sine", vol / (1 + k)));
  }
  const SHOTS: Record<string, [() => void, string]> = {
    clink: [() => modal([2100, 3390, 5120], 0.35, 0.25), "[clink]"],
    ring: [() => modal([880, 1760, 2640, 3960], 1.4, 0.2), "[metallic ring]"],
    thud: [() => thump(180, 0.25, 0.5), "[dull thud]"],
    beep: [() => blip(1800, 0.09, "square", 0.08), "[beep]"],
    clank: [() => (modal([600, 1400, 2900], 0.4, 0.35), thump(400, 0.2, 0.4)), "[clank! blade hits debris]"],
    pull: [() => (thump(300, 0.35, 0.35), blip(60, 0.3, "sawtooth", 0.15, 1.6)), "[pull cord]"],
    spade: [() => (thump(700, 0.12, 0.5), thump(160, 0.25, 0.35)), "[spade bites into soil]"],
    trowel: [() => thump(900, 0.1, 0.3), ""],
    click: [() => blip(2400, 0.03, "square", 0.08), ""],
    bark: [() => (blip(520, 0.12, "sawtooth", 0.25, 0.6), setTimeout(() => blip(480, 0.14, "sawtooth", 0.22, 0.55), 180)), "[dog barks]"],
    timber: [() => (thump(120, 1.6, 0.9), modal([90, 140], 1.2, 0.3)), "[creak… crash]"],
    split: [() => (thump(1200, 0.08, 0.5), thump(200, 0.3, 0.4)), "[log splits]"],
    saw: [() => thump(3000, 0.25, 0.2), ""],
    hedge: [() => thump(4000, 0.08, 0.15), ""],
    shutter: [() => (thump(5000, 0.03, 0.4), setTimeout(() => thump(3000, 0.04, 0.3), 60)), "[shutter]"],
    backfill: [() => thump(500, 0.2, 0.4), ""],
    throw: [() => thump(400, 0.25, 0.4), "[snow thrown aside]"],
  };
  // recorded takes for these, once loaded: [bank(s), volume, playback rate]
  const SAMPLED: Record<string, [string[], number, number]> = {
    spade: [["spade", "spade2"], 0.9, 1], backfill: [["spade", "spade2"], 0.6, 0.85], pull: [["pull"], 0.8, 1],
    split: [["split"], 0.9, 1], saw: [["saw"], 0.6, 1], throw: [["throw", "scoop"], 0.8, 1],
  };
  const lastShot: Record<string, number> = {};
  function shot(name: string) {
    const s = SHOTS[name];
    if (!s || !ac) return;
    const now = ac.currentTime;
    if (now - (lastShot[name] ?? 0) < 0.08) return;
    lastShot[name] = now;
    const smp = SAMPLED[name];
    let played = false;
    if (name === "bark" && H.dog) {
      const [vol, pan] = place(H.dog.x, H.dog.z);
      played = sample(Math.random() < 0.6 ? "bark" : "bark2", 1.1 * vol, 1, pan);
    } else if (smp) played = sample(smp[0][Math.floor(Math.random() * smp[0].length)], smp[1], smp[2]);
    if (!played) s[0]();
    if (s[1]) subtitle(s[1]);
  }

  // ---------- radio ----------
  const SCALES = [[0, 3, 5, 7, 10], [0, 2, 4, 7, 9], [0, 2, 4, 5, 7, 9, 11], [0, 3, 7, 10, 14], []];
  function radioOn(ch: number, bulletin: string) {
    if (!ac) return;
    radioOff();
    const g = ac.createGain();
    g.gain.value = 0.18;
    g.connect(bus.music);
    const r = { g, ch, timer: 0 };
    radio = r;
    const root = [110, 98, 130.8, 87.3][ch] ?? 110;
    let step = 0;
    const play = () => {
      if (radio !== r || !ac) return;
      if (ch === 4) {
        speak(["…and that's a tremendous strike from the Mill Lane Rovers! Unbelievable scenes at the Parkway.", "Coming up after the break: the weekend fixtures and the weather.", bulletin][step++ % 3]);
        r.timer = window.setTimeout(play, 9000);
        return;
      }
      const sc = SCALES[ch];
      const t = ac.currentTime;
      // a simple chord stab + walking melody: original, procedural, nothing licensed
      for (const k of [0, 2, 4]) {
        const o = ac.createOscillator();
        o.type = ch === 0 ? "sawtooth" : ch === 3 ? "sine" : "triangle";
        o.frequency.value = root * Math.pow(2, sc[(step + k) % sc.length] / 12);
        const og = ac.createGain();
        og.gain.setValueAtTime(0.06, t);
        og.gain.exponentialRampToValueAtTime(0.001, t + 0.9);
        o.connect(og).connect(g);
        o.start(t);
        o.stop(t + 1);
      }
      const o = ac.createOscillator();
      o.type = "square";
      o.frequency.value = root * 2 * Math.pow(2, sc[(step * 3) % sc.length] / 12);
      const og = ac.createGain();
      og.gain.setValueAtTime(0.03, t + 0.25);
      og.gain.exponentialRampToValueAtTime(0.001, t + 0.6);
      o.connect(og).connect(g);
      o.start(t + 0.25);
      o.stop(t + 0.7);
      step++;
      if (step % 48 === 0) speak(bulletin);
      r.timer = window.setTimeout(play, ch === 3 ? 900 : 500);
    };
    play();
  }
  function radioOff() {
    if (radio) {
      clearTimeout(radio.timer);
      radio.g.disconnect();
      radio = null;
    }
    speechSynthesis?.cancel();
  }
  function speak(text: string) {
    if (!("speechSynthesis" in window) || !text) return;
    const u = new SpeechSynthesisUtterance(text);
    u.rate = 1.05;
    u.volume = getVol().master * getVol().music;
    speechSynthesis.speak(u);
    subtitle(`📻 ${text}`);
  }

  /** Per-frame update from the HUD state. */
  function update(h: any, active: boolean, env: { rain: number; wind: number; hour: number; month: number; ducking: number }) {
    if (!ac) return;
    const t = ac.currentTime;
    const v = getVol();
    const on = active ? v.master : 0;
    bus.effects.gain.setTargetAtTime(on * v.effects, t, 0.1);
    bus.ambience.gain.setTargetAtTime(on * v.ambience, t, 0.3);
    bus.music.gain.setTargetAtTime(on * v.music * (1 - env.ducking * 0.7), t, 0.2); // music ducks under loud tools
    H = h;
    for (const n of h.sounds ?? []) seenAt[n] = t;
    const heard = (n: string, hold = 0.25) => t - (seenAt[n] ?? -9) < hold;
    const want: Record<string, [number, number]> = {}; // recorded loops: [gain, playback rate]
    const has = (n: string) => !!voice[n];
    // pressure washer: the jet follows pressure and distance; the synth band adds the material's tone on top
    const MAT_HZ = [1500, 1700, 2600, 1300, 1200, 1200, 3800, 900, 950, 3200, 1000];
    const p = Math.min((h.spray_p ?? 0) / 0.15, 1);
    const near = 1.15 - Math.min(h.spray_dist ?? 0, 4) * 0.08;
    const jetOn = h.tool_id === 1 && (h.busy || p > 0);
    want.jet = [jetOn ? 0.18 + 0.32 * p : 0, 0.85 + 0.25 * p * near]; // water hitting the ground is loud even when it's too weak to clean
    spray.g.gain.setTargetAtTime(p * (has("jet") ? 0.12 : 0.3), t, 0.05);
    spray.f.frequency.setTargetAtTime((MAT_HZ[h.spray_mat ?? 0] ?? 1400) * (1.2 - Math.min(h.spray_dist ?? 0, 4) * 0.1), t, 0.05);
    // engines and motors (synth fallback until the recordings load)
    let hz = 0, gain = 0, cutoff = 500, wh = 0, whHz = 0;
    if (h.tool_id === 1 && (h.busy || p > 0)) {
      want.washer = [h.gas ? 0.35 : 0.3, h.gas ? 0.78 : 1]; // a petrol unit runs slower and deeper than the induction motor
      if (h.gas || !has("washer")) (hz = h.gas ? 38 : 95), (gain = (h.gas ? 0.12 : 0.05) * (has("washer") ? 0.4 : 1));
    }
    if (h.tool_id === 2) {
      const load = Math.min(h.mow_load ?? 0, 2.5);
      const sag = 1 - Math.min(load, 1.5) * 0.12; // the engine note drops as thick grass loads the blade
      if (h.mow_power === 2 && h.engine) {
        want[h.riding ? "rider" : "mower_p"] = [h.mowing ? 0.5 : 0.3, (h.mowing ? 1 : 0.8) * sag];
        if (!has("mower_p")) (hz = (h.mowing ? 55 : 32) * (1 - Math.min(load, 1.5) * 0.18)), (gain = h.mowing ? 0.16 : 0.08), (cutoff = 700 - load * 120);
      } else if (h.mow_power === 1 && h.mowing) {
        want.mower_e = [0.35, sag];
        if (!has("mower_e")) (wh = 0.05), (whHz = 1100 * (1 - Math.min(load, 1.5) * 0.15)), (hz = 190 * (1 - load * 0.1)), (gain = 0.03);
      } else if (h.mow_power === 0 && h.mowing) {
        want.reel = [0.45, 1];
      }
    }
    if (heard("trimmer")) want.trimmer = [0.4, 1];
    if (heard("chainsaw", 0.6)) want.chainsaw = [0.5, 1];
    if (heard("hedge_e", 0.3)) want.hedge = [0.4, 1];
    if (heard("blower")) want.blower = [0.45, 1];
    if (heard("hose")) want.hose = [0.35, 1];
    if (heard("shovel")) want.scrape = [0.45, 1];
    if (heard("rake", 0.4)) want.rake = [0.5, 1];
    if (!has("trimmer") && heard("trimmer")) (hz = 120), (gain = 0.1), (cutoff = 2500);
    if (!has("chainsaw") && heard("chainsaw", 0.6)) (hz = 140), (gain = 0.18), (cutoff = 3000);
    let hissHz = 0, hissG = 0;
    if (!has("blower") && heard("blower")) (hissHz = 1200), (hissG = 0.18);
    else if (!has("hose") && heard("hose")) (hissHz = 3500), (hissG = 0.07);
    else if (!has("reel") && h.tool_id === 2 && h.mow_power === 0 && h.mowing) (hissHz = 4500), (hissG = 0.06);
    if (hissHz) hiss.f.frequency.setTargetAtTime(hissHz, t, 0.05);
    hiss.g.gain.setTargetAtTime(hissG, t, hissG ? 0.05 : 0.15);
    motor.o.frequency.setTargetAtTime(Math.max(hz, 1), t, 0.12);
    motor.o2.frequency.setTargetAtTime(Math.max(hz * 0.5, 1), t, 0.12);
    motor.f.frequency.setTargetAtTime(cutoff, t, 0.1);
    motor.g.gain.setTargetAtTime(gain, t, 0.12);
    whine.o.frequency.setTargetAtTime(Math.max(whHz, 1), t, 0.1);
    whine.g.gain.setTargetAtTime(wh, t, 0.1);
    // ambience: wind and rain; birds by day (a full chorus at dawn in spring and summer, a lone robin in winter),
    // crickets on summer nights
    const w = Math.min(env.wind / 60, 1);
    want.wind = [w * 0.35, 0.8 + w * 0.4];
    want.rain = [Math.min(env.rain / 4, 1) * 0.5, 1];
    const day = env.hour > 5 && env.hour < 19.5 && env.rain < 0.5 && env.wind < 45;
    const spring = env.month >= 3 && env.month <= 8;
    const dawn = spring && env.hour > 4.5 && env.hour < 8.5;
    want.birds = [day || dawn ? (dawn ? 0.4 : spring ? 0.22 : 0.07) : 0, 1];
    const summerNight = env.month >= 6 && env.month <= 8 && (env.hour > 21 || env.hour < 4);
    want.crickets = [summerNight ? 0.22 : 0, 1];
    for (const n of LOOPS) {
      const [g, r] = want[n] ?? [0, 1];
      voice[n]?.g.gain.setTargetAtTime(g, t, g > 0 ? 0.08 : 0.2);
      if (g > 0) voice[n]?.s.playbackRate.setTargetAtTime(r, t, 0.15);
    }
    if (!has("wind")) (wind.g.gain.setTargetAtTime(w * 0.12, t, 0.5), wind.f.frequency.setTargetAtTime(250 + env.wind * 8, t, 0.5));
    else wind.g.gain.setTargetAtTime(0, t, 0.5);
    rain.g.gain.setTargetAtTime(has("rain") ? 0 : Math.min(env.rain / 4, 1) * 0.15, t, 0.5);
    crickets.g.gain.setTargetAtTime(summerNight && !has("crickets") ? 0.015 : 0, t, 1);
    if (dawn && !has("birds") && env.rain < 0.5 && Math.random() < 0.04) {
      const f = 2500 + Math.random() * 2500;
      const tt = ac.currentTime;
      const o = ac.createOscillator();
      o.frequency.setValueAtTime(f, tt);
      o.frequency.exponentialRampToValueAtTime(f * (0.7 + Math.random() * 0.6), tt + 0.12);
      const g = ac.createGain();
      g.gain.setValueAtTime(0.02, tt);
      g.gain.exponentialRampToValueAtTime(0.0005, tt + 0.15);
      o.connect(g).connect(bus.ambience);
      o.start(tt);
      o.stop(tt + 0.2);
    }
  }
  /** Test hook: which recordings have loaded, and the loops currently audible. */
  const debug = () => ({ loaded: Object.keys(buf).length, playing: Object.entries(voice).filter(([, v]) => v.g.gain.value > 0.01).map(([n, v]) => `${n}:${v.g.gain.value.toFixed(2)}@${v.s.playbackRate.value.toFixed(2)}`) });
  return { init, update, shot, radioOn, radioOff, speak, debug, get ctx() { return ac; } };
}
