/**
 * The small TONIQ button that appears next to text you highlight.
 * It is only a picture: the click itself is caught by TONIQ's mouse watcher,
 * so the app you're typing in keeps focus and your selection.
 */
export default function Bubble() {
  document.documentElement.classList.add("bubble-page");
  return (
    <div className="bubble" title="Check with TONIQ">
      <span className="logo-dot" />
    </div>
  );
}
