const opening = document.getElementById('opening');
const retry = opening.querySelector('button');
retry.addEventListener('click', () => location.reload());
const slow = setTimeout(() => {
  opening.querySelector('span').textContent = 'Your library is taking longer than expected.';
  retry.hidden = false;
}, 20000);
window.addEventListener('flutter-first-frame', () => {
  clearTimeout(slow);
  opening.remove();
}, { once: true });
