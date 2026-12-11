export function signalThresholdOptions() {
  return Array.from({ length: 10 }, (_, index) => 50 + index * 5);
}

export function pollingRateSegments(samples, polling, now = Date.now()) {
  if (!Array.isArray(samples) || samples.length < 2) return [];
  const minimum = Math.round(polling * 0.75);
  const maximum = Math.round(polling * 1.15);
  const point = sample => {
    const at = Number(sample.atMs) || now;
    const x = 884 - Math.min(60000, Math.max(0, now - at)) / 60000 * 834;
    const hz = Number(sample.hz) || 0;
    const y = 18 + (maximum - hz) / (maximum - minimum) * 296;
    return `${x.toFixed(1)},${Math.max(6, Math.min(306, y)).toFixed(1)}`;
  };
  const segments = [];
  for (let index = 1; index < samples.length; index++) {
    if (Number(samples[index].atMs) - Number(samples[index - 1].atMs) <= 1000) {
      segments.push(`${point(samples[index - 1])} ${point(samples[index])}`);
    }
  }
  return segments;
}
