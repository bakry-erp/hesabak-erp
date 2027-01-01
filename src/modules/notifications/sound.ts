const soundPatterns: Record<string, { frequencies: number[]; duration: number; wave: OscillatorType }> = {
  bell: { frequencies: [880, 1175], duration: 0.16, wave: "sine" },
  soft: { frequencies: [660, 880], duration: 0.19, wave: "sine" },
  urgent: { frequencies: [740, 990, 740], duration: 0.13, wave: "triangle" },
  cash: { frequencies: [1046, 1318], duration: 0.12, wave: "triangle" },
  success: { frequencies: [523, 659, 784], duration: 0.15, wave: "sine" },
};

let audioContext: AudioContext | null = null;

export async function playNotificationSound(sound: string, volume = 0.65): Promise<void> {
  if (typeof window === "undefined" || !window.AudioContext) return;
  try {
    audioContext ??= new window.AudioContext();
    if (audioContext.state === "suspended") await audioContext.resume();
    const context = audioContext;
    const pattern = soundPatterns[sound] ?? soundPatterns.bell;
    const safeVolume = Math.max(0, Math.min(1, volume));
    if (safeVolume <= 0) return;

    const now = context.currentTime + 0.015;
    pattern.frequencies.forEach((frequency, index) => {
      const startAt = now + index * (pattern.duration + 0.045);
      const oscillator = context.createOscillator();
      const gain = context.createGain();
      oscillator.type = pattern.wave;
      oscillator.frequency.setValueAtTime(frequency, startAt);
      gain.gain.setValueAtTime(0.0001, startAt);
      gain.gain.exponentialRampToValueAtTime(Math.max(0.0002, safeVolume * 0.16), startAt + 0.018);
      gain.gain.exponentialRampToValueAtTime(0.0001, startAt + pattern.duration);
      oscillator.connect(gain);
      gain.connect(context.destination);
      oscillator.start(startAt);
      oscillator.stop(startAt + pattern.duration + 0.02);
    });
  } catch {
    // Sound must never block local data operations.
  }
}
