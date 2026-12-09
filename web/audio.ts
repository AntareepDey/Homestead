// Procedural audio (Web Audio, no assets): tools that respond to what they touch, mowers whose engine bogs down
// in thick grass, one-shot impacts, ambience by season and time of day, a radio with a spoken weather bulletin,
// and subtitles for meaningful sounds.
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
  };
  const lastShot: Record<string, number> = {};
  function shot(name: string) {
    const s = SHOTS[name];
    if (!s || !ac) return;
    const now = ac.currentTime;
    if (now - (lastShot[name] ?? 0) < 0.08) return;
    lastShot[name] = now;
    s[0]();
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
    // pressure washer jet: pitch by material and distance
    const MAT_HZ = [1500, 1700, 2600, 1300, 1200, 1200, 3800, 900, 950, 3200, 1000];
    const p = Math.min((h.spray_p ?? 0) / 0.15, 1);
    spray.g.gain.setTargetAtTime(p * 0.3, t, 0.05);
    spray.f.frequency.setTargetAtTime((MAT_HZ[h.spray_mat ?? 0] ?? 1400) * (1.2 - Math.min(h.spray_dist ?? 0, 4) * 0.1), t, 0.05);
    // engines and motors
    let hz = 0, gain = 0, cutoff = 500, wh = 0, whHz = 0;
    if (h.tool_id === 1 && h.busy) {
      hz = h.gas ? 38 : 95;
      gain = h.gas ? 0.12 : 0.05;
    }
    if (h.tool_id === 2) {
      const load = Math.min(h.mow_load ?? 0, 2.5);
      if (h.mow_power === 2 && h.engine) {
        // petrol: idles at ~30 Hz firing, revs to ~55 Hz, drops audibly under load in thick grass
        hz = (h.mowing ? 55 : 32) * (1 - Math.min(load, 1.5) * 0.18);
        gain = h.mowing ? 0.16 : 0.08;
        cutoff = 700 - load * 120;
      } else if (h.mow_power === 1 && h.mowing) {
        wh = 0.05;
        whHz = 1100 * (1 - Math.min(load, 1.5) * 0.15); // brushless whine sags as the blade loads up
        hz = 190 * (1 - load * 0.1);
        gain = 0.03;
      } else if (h.mow_power === 0 && h.mowing) {
        hiss.f.frequency.setTargetAtTime(4500, t, 0.05); // reel: a fast whirring snip
        hiss.g.gain.setTargetAtTime(0.06, t, 0.05);
      }
    }
    if ((h.sounds ?? []).includes("trimmer")) (hz = 120), (gain = 0.1), (cutoff = 2500);
    if ((h.sounds ?? []).includes("chainsaw")) (hz = 140), (gain = 0.18), (cutoff = 3000);
    if ((h.sounds ?? []).includes("blower")) {
      hiss.f.frequency.setTargetAtTime(1200, t, 0.05);
      hiss.g.gain.setTargetAtTime(0.18, t, 0.05);
    } else if ((h.sounds ?? []).includes("hose")) {
      hiss.f.frequency.setTargetAtTime(3500, t, 0.05);
      hiss.g.gain.setTargetAtTime(0.07, t, 0.05);
    } else if (!(h.tool_id === 2 && h.mow_power === 0 && h.mowing)) hiss.g.gain.setTargetAtTime(0, t, 0.15);
    motor.o.frequency.setTargetAtTime(Math.max(hz, 1), t, 0.12);
    motor.o2.frequency.setTargetAtTime(Math.max(hz * 0.5, 1), t, 0.12);
    motor.f.frequency.setTargetAtTime(cutoff, t, 0.1);
    motor.g.gain.setTargetAtTime(gain, t, 0.12);
    whine.o.frequency.setTargetAtTime(Math.max(whHz, 1), t, 0.1);
    whine.g.gain.setTargetAtTime(wh, t, 0.1);
    // ambience: wind, rain, the dawn chorus in spring and early summer, crickets on summer nights
    wind.g.gain.setTargetAtTime(Math.min(env.wind / 60, 1) * 0.12, t, 0.5);
    wind.f.frequency.setTargetAtTime(250 + env.wind * 8, t, 0.5);
    rain.g.gain.setTargetAtTime(Math.min(env.rain / 4, 1) * 0.15, t, 0.5);
    const summerNight = env.month >= 6 && env.month <= 8 && (env.hour > 21 || env.hour < 4);
    crickets.g.gain.setTargetAtTime(summerNight ? 0.015 : 0, t, 1);
    const dawn = env.month >= 3 && env.month <= 7 && env.hour > 4.5 && env.hour < 8.5 && env.rain < 0.5;
    if (dawn && Math.random() < 0.04) {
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
  return { init, update, shot, radioOn, radioOff, speak, get ctx() { return ac; } };
}
