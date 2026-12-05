const $ = (i) => document.getElementById(i);
chrome.storage.local.get('arcmate').then(({ arcmate: c = {} }) => {
  $('h').value = c.host || ''; $('t').value = c.token || '';
  $('s').textContent = c.paused ? 'paused' : (c.host ? 'connected to ' + c.host : 'not paired');
});
$('save').onclick = async () => {
  const { arcmate: c = {} } = await chrome.storage.local.get('arcmate');
  await chrome.storage.local.set({ arcmate: { ...c, host: $('h').value.trim().replace(/\/$/, ''), token: $('t').value.trim() } });
  $('s').textContent = 'saved';
};
$('pause').onclick = async () => {
  const { arcmate: c = {} } = await chrome.storage.local.get('arcmate');
  await chrome.storage.local.set({ arcmate: { ...c, paused: !c.paused } });
  $('s').textContent = c.paused ? 'resumed' : 'paused';
};
