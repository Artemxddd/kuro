/** Режим слушания трека: большая обложка и текст песни на весь экран */
class Listen {
  /** Открыт ли полноэкранный режим */
  open = $state(false);

  show() {
    this.open = true;
  }

  hide() {
    this.open = false;
  }

  toggle() {
    this.open = !this.open;
  }
}

export const listen = new Listen();
