import 'dart:async';

import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';

class ChatPlace extends ScrollController {
  ChatPlace(double spot, {required this.shifted})
    : _held = spot > near,
      super(initialScrollOffset: spot);

  static const near = 24.0;

  final VoidCallback shifted;
  GlobalKey? newest;
  final _laid = <GlobalKey, double>{};
  final _tall = <GlobalKey, double>{};
  final _toggled = <GlobalKey>{};
  GlobalKey? _entering;
  Timer? _closing;
  double _room = 0, gained = 0;
  bool _held, _resized = false, _loose = false;

  bool get held => _held;

  void within(double room) {
    if (room == _room) return;
    _room = room;
    _resized = true;
  }

  void enters(GlobalKey row) => _entering = row;

  void hold() => _held = true;

  void follow() {
    _held = false;
    gained = 0;
    _toggled.clear();
  }

  void toggles(
    GlobalKey row, {
    required bool opens,
    required bool seen,
    required bool working,
  }) {
    _closing?.cancel();
    _loose = !opens && !seen;
    if (_loose) {
      _closing = Timer(const Duration(milliseconds: 450), () => _loose = false);
    }
    if (working) return;
    hold();
    _toggled.add(row);
    if (_laid[row] case final now?) _tall[row] = now;
  }

  double _grown() {
    var by = 0.0;
    final resized = _resized;
    _resized = false;
    for (final row in {?newest, ..._toggled}) {
      final now = _laid[row], before = _tall[row];
      if (now == null) {
        _tall.remove(row);
        continue;
      }
      _tall[row] = now;
      if (before != null) {
        if (_held && !_loose && !resized) by += now - before;
      } else if (row == _entering) {
        _entering = null;
        by += now;
      }
    }
    return by;
  }

  double? _moved(double pixels, double least, double most) {
    final by = _grown();
    if (by == 0) return null;
    final to = (pixels + by).clamp(least, most);
    if (to == pixels) return null;
    if (_held) {
      gained += to - pixels;
      if (to <= least) follow();
      shifted();
    }
    return to;
  }

  @override
  ScrollPosition createScrollPosition(
    ScrollPhysics physics,
    ScrollContext context,
    ScrollPosition? oldPosition,
  ) => _ChatPosition(
    this,
    physics: physics,
    context: context,
    oldPosition: oldPosition,
    initialPixels: initialScrollOffset,
  );

  @override
  void dispose() {
    _closing?.cancel();
    super.dispose();
  }
}

class _ChatPosition extends ScrollPositionWithSingleContext {
  _ChatPosition(
    this.place, {
    required super.physics,
    required super.context,
    super.oldPosition,
    super.initialPixels,
  });
  final ChatPlace place;

  @override
  bool applyContentDimensions(double minScrollExtent, double maxScrollExtent) {
    if (place._moved(pixels, minScrollExtent, maxScrollExtent) case final to?) {
      correctPixels(to);
      return false;
    }
    return super.applyContentDimensions(minScrollExtent, maxScrollExtent);
  }
}

class ChatRow extends SingleChildRenderObjectWidget {
  const ChatRow(this.place, this.row, {super.child, super.key});
  final ChatPlace place;
  final GlobalKey row;

  @override
  RenderObject createRenderObject(BuildContext context) =>
      _RenderChatRow(place, row);

  @override
  void updateRenderObject(
    BuildContext context,
    covariant RenderObject renderObject,
  ) => (renderObject as _RenderChatRow)
    ..place = place
    ..row = row;
}

class _RenderChatRow extends RenderProxyBox {
  _RenderChatRow(this.place, this.row);
  ChatPlace place;
  GlobalKey row;

  @override
  void performLayout() {
    super.performLayout();
    place._laid[row] = size.height;
  }

  @override
  void detach() {
    place._laid.remove(row);
    super.detach();
  }

  @override
  void attach(PipelineOwner owner) {
    super.attach(owner);
    if (hasSize) place._laid[row] = size.height;
  }
}
