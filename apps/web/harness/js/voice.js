// Voice mode (2026-11-28 parity, owner: "paniru"): talk to Arcnave and hear the answer, hands free, as Claude's voice
// mode does (Claude desktop: the voice button beside the message box; ha-11817273:66 mentions starting a chat in voice
// mode). Built from what this app already has, nothing goes online beyond the chat's own model:
//   listen (microphone, stops after ~1.2 s of quiet once you have spoken) -> local Whisper (/api/transcribe)
//   -> the message is sent like a typed one (the safety screen first, in the bridge) -> the answer is read aloud with
//   the system's voices (speechSynthesis) -> listen again. Tap the orb to skip waiting; End closes it.
import { el, iconBtn, toast, modalKeys } from './util.js';
import { icon } from './icons.js';
import { api } from './api.js';

let open = null;

export function startVoice({ send, isBusy }) {
  if (open) return;
  const ov = el('div', 'voice');
  ov.setAttribute('role', 'dialog'); ov.setAttribute('aria-label', 'Voice mode');
  const orb = el('button', 'voice-orb'); orb.type = 'button';
  orb.appendChild(icon('mic', { size: 34 }));
  const status = el('p', 'voice-status', 'Starting…');
  status.setAttribute('aria-live', 'polite');
  const heard = el('p', 'voice-heard');
  const end = el('button', 'an-btn an-btn--secondary voice-end', 'End voice mode'); end.type = 'button';
  const x = iconBtn('x', 'End voice mode', { size: 20, cls: 'ib voice-x' });
  ov.append(x, orb, status, heard, end);
  document.body.appendChild(ov);
  // 2026-11-29 audit U7: a modal dialog by the WAI-ARIA APG Dialog (Modal) pattern: Tab stays inside, Esc ends voice
  // mode, and the focus goes back to the button that opened it (modalKeys, util.js)
  const release = modalKeys(ov, { onEscape: () => close() });
  let alive = true, rec = null, stage = 'idle';
  const say = (t) => { status.textContent = t; };

  const stopRec = () => { if (!rec) return null; const r = rec; rec = null; clearInterval(r.tick); r.proc.disconnect(); r.src.disconnect(); r.stream.getTracks().forEach((t) => t.stop()); r.ac.close(); return r; };
  const close = () => { if (!alive) return; alive = false; stopRec(); speechSynthesis.cancel(); removeEventListener('arcnave:answer', onAnswer); ov.remove(); open = null; release(); };
  end.addEventListener('click', close); x.addEventListener('click', close);

  async function listen() {
    if (!alive) return;
    if (isBusy()) { say('Arcnave is still answering…'); setTimeout(listen, 800); return; }
    stage = 'listen';
    let stream;
    try { stream = await navigator.mediaDevices.getUserMedia({ audio: { channelCount: 1, echoCancellation: true, noiseSuppression: true } }); }
    catch (e) { toast('Could not use the microphone: ' + (e.message || e.name)); close(); return; }
    // closed while the microphone was opening: let it go at once (audit 2026-11-28: the mic stayed on)
    if (!alive) { stream.getTracks().forEach((t) => t.stop()); return; }
    const ac = new AudioContext(), src = ac.createMediaStreamSource(stream), proc = ac.createScriptProcessor(4096, 1, 1);
    const chunks = [];
    let spoke = false, quietSince = 0, t0 = Date.now();
    proc.onaudioprocess = (ev) => {
      const d = ev.inputBuffer.getChannelData(0);
      chunks.push(new Float32Array(d));
      let e = 0; for (let k = 0; k < d.length; k += 4) e += d[k] * d[k];
      const rms = Math.sqrt(e / (d.length / 4));
      orb.style.setProperty('--lvl', Math.min(1, rms * 12).toFixed(2));
      if (rms > 0.02) { spoke = true; quietSince = 0; } else if (spoke && !quietSince) quietSince = Date.now();
    };
    src.connect(proc); proc.connect(ac.destination);
    rec = { stream, ac, src, proc, chunks, rate: ac.sampleRate,
      tick: setInterval(() => {
        const long = Date.now() - t0 > 60000;
        if ((spoke && quietSince && Date.now() - quietSince > 1200) || long) finish();
      }, 150) };
    orb.classList.add('is-listening'); say('Listening… (tap when you are done)');
  }

  async function finish() {
    const r = stopRec(); if (!r || !alive) return;
    orb.classList.remove('is-listening'); orb.style.removeProperty('--lvl');
    let peak = 0;
    for (const c of r.chunks) { let e = 0; for (let k = 0; k < c.length; k += 4) e += c[k] * c[k]; peak = Math.max(peak, Math.sqrt(e / (c.length / 4))); }
    if (peak < 0.012) { say('I could not hear you. Check the microphone in Windows Sound settings.'); setTimeout(listen, 1500); return; }
    stage = 'think'; say('Turning speech into text…');
    const { toWav16k } = await import('./composer.js');
    const wav = toWav16k(r.chunks, r.rate);
    let text = '';
    try { text = ((await api('/api/transcribe', { method: 'POST', raw: true, body: wav, headers: { 'Content-Type': 'audio/wav' } })) || {}).text || ''; }
    catch (e) { say('Could not turn that into text: ' + e.message); setTimeout(listen, 1500); return; }
    text = text.trim();
    if (!text) { say('I did not hear anything.'); setTimeout(listen, 800); return; }
    heard.textContent = '“' + text + '”';
    say('Thinking…'); orb.classList.add('is-thinking');
    if (send(text) === false) { orb.classList.remove('is-thinking'); setTimeout(listen, 1500); }
  }

  function onAnswer(e) {
    if (!alive || stage !== 'think') return;
    orb.classList.remove('is-thinking');
    const md = String(e.detail && e.detail.text || '');
    stage = 'speak'; say('Speaking… (tap to stop)'); orb.classList.add('is-speaking');
    const text = md.replace(/```[\s\S]*?```/g, ' ').replace(/`([^`]*)`/g, '$1').replace(/!\[[^\]]*\]\([^)]*\)/g, '')
      .replace(/\[([^\]]+)\]\([^)]*\)/g, '$1').replace(/\[\d+\]/g, '').replace(/^\s*files?:.*$/gim, '').replace(/[#*_>|~]{1,3}/g, ' ').replace(/\s+/g, ' ').trim();
    const tamil = /[஀-௿]/.test(text);
    const voice = speechSynthesis.getVoices().find((v) => (tamil ? /^ta/i : /^en-(IN|GB|US)/i).test(v.lang));
    const parts = text.match(/[^.!?।]+[.!?।]?/g) || [text];
    let left = parts.length;
    if (!left || !text) { orb.classList.remove('is-speaking'); listen(); return; }
    for (const p of parts) {
      const u = new SpeechSynthesisUtterance(p.trim());
      if (voice) { u.voice = voice; u.lang = voice.lang; } else if (tamil) u.lang = 'ta-IN';
      u.onend = u.onerror = () => { if (--left === 0 && alive && stage === 'speak') { orb.classList.remove('is-speaking'); listen(); } };
      speechSynthesis.speak(u);
    }
  }
  addEventListener('arcnave:answer', onAnswer);

  orb.addEventListener('click', () => {
    if (stage === 'listen') finish();
    else if (stage === 'speak') { stage = 'idle'; speechSynthesis.cancel(); orb.classList.remove('is-speaking'); listen(); }
  });
  open = { close };
  orb.focus();
  listen();
}
