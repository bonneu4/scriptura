// 포인터로 끌기(서재의 표지, 모음의 조각). HTML 끌어 놓기는 자료 넣기의 폴더 끌어 놓기와 겹쳐서 쓰지 않는다.

/** item 을 누른 뒤의 끌기를 따라간다. 놓으면 end(true), 취소되면(창 밖, 다른 앱이 포인터를 가져감) end(false).
 *  끌기 표시(dragging, dragging-item)는 끄는 쪽이 붙이고, 끝낼 때 여기서 함께 거둔다 */
export function trackDrag(item: HTMLElement, move: (e: PointerEvent) => void, end: (drop: boolean) => void) {
  const finish = (drop: boolean) => {
    document.removeEventListener('pointermove', move);
    document.removeEventListener('pointerup', up);
    document.removeEventListener('pointercancel', cancel);
    window.removeEventListener('blur', cancel);
    document.body.classList.remove('dragging-item');
    item.classList.remove('dragging');
    item.style.transform = '';
    end(drop);
  };
  const up = () => finish(true);
  const cancel = () => finish(false);
  document.addEventListener('pointermove', move);
  document.addEventListener('pointerup', up);
  document.addEventListener('pointercancel', cancel);
  window.addEventListener('blur', cancel);
}
