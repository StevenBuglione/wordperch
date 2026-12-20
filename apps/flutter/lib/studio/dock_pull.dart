import 'package:flutter/gestures.dart';
import 'package:flutter/widgets.dart';

class DockPull {
  DockPull._(this.element, this._start, this._distance, this._viewId)
    : _position = _start;

  final Element element;
  final Offset _start;
  final double _distance;
  final int _viewId;
  Offset _position;
  double progress = 0;
  static const _pointer = 44;

  static DockPull start(Element dock) {
    if (MediaQuery.disableAnimationsOf(dock) ||
        ModalRoute.isCurrentOf(dock) != true) {
      throw StateError('Return to the mini player with motion enabled.');
    }
    final box = dock.findRenderObject()! as RenderBox;
    final top = box.localToGlobal(Offset.zero).dy;
    final center = box.localToGlobal(box.size.center(Offset.zero));
    final view = View.of(dock).viewId;
    final hit = HitTestResult();
    final binding = WidgetsBinding.instance;
    binding.hitTestInView(hit, center, view);
    if (top <= 0 || !hit.path.any((entry) => entry.target == box)) {
      throw StateError('Wait until the mini player is visible.');
    }
    binding.handlePointerEvent(
      PointerDownEvent(viewId: view, pointer: _pointer, position: center),
    );
    return DockPull._(dock, center, top, view);
  }

  void move(double fraction) {
    final next = _start - Offset(0, _distance * fraction);
    WidgetsBinding.instance.handlePointerEvent(
      PointerMoveEvent(
        viewId: _viewId,
        pointer: _pointer,
        position: next,
        delta: next - _position,
      ),
    );
    _position = next;
    progress = fraction;
  }

  void cancel() {
    WidgetsBinding.instance.handlePointerEvent(
      PointerCancelEvent(
        viewId: _viewId,
        pointer: _pointer,
        position: _position,
      ),
    );
  }
}
