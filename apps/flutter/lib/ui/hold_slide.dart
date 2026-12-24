import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';

import 'haptics.dart';

class SlideRow extends StatefulWidget {
  const SlideRow({required this.run, required this.builder, super.key});
  final VoidCallback run;
  final Widget Function(BuildContext context, {required bool under}) builder;

  @override
  State<SlideRow> createState() => SlideRowState();
}

class SlideRowState extends State<SlideRow> {
  bool _under = false;

  void _mark({required bool under}) {
    if (mounted && under != _under) setState(() => _under = under);
  }

  @override
  Widget build(BuildContext context) => MetaData(
    metaData: this,
    behavior: HitTestBehavior.opaque,
    child: widget.builder(context, under: _under),
  );
}

class SlideArea extends StatefulWidget {
  const SlideArea({required this.child, super.key});
  final Widget child;

  @override
  State<SlideArea> createState() => SlideAreaState();
}

class SlideAreaState extends State<SlideArea> {
  static final _open = <SlideAreaState>[];

  @override
  void initState() {
    super.initState();
    _open.add(this);
  }

  @override
  void dispose() {
    _open.remove(this);
    super.dispose();
  }

  @override
  Widget build(BuildContext context) =>
      MetaData(metaData: this, child: widget.child);
}

class HoldSlide {
  HoldSlide(BuildContext context, this._from)
    : _view = View.of(context).viewId,
      _before = Set.of(SlideAreaState._open);

  static const slack = 12.0;

  final int _view;
  final Offset _from;
  final Set<SlideAreaState> _before;
  SlideRowState? _row;
  bool _sliding = false;

  bool get sliding => _sliding;

  SlideAreaState? get _area =>
      SlideAreaState._open.where((area) => !_before.contains(area)).lastOrNull;

  SlideRowState? _at(Offset finger) {
    final area = _area;
    if (area == null) return null;
    final hits = HitTestResult();
    WidgetsBinding.instance.hitTestInView(hits, finger, _view);
    SlideRowState? row;
    for (final hit in hits.path) {
      if (hit.target case RenderMetaData(:final metaData)) {
        if (metaData is SlideRowState) row ??= metaData;
        if (metaData == area) return row;
      }
    }
    return null;
  }

  void _lights(SlideRowState? row) {
    if (row == _row) return;
    _row?._mark(under: false);
    _row = row;
    if (row == null) return;
    row._mark(under: true);
    Haptics.selection();
  }

  void move(Offset finger) {
    if (!_sliding && (finger - _from).distance < slack) return;
    _sliding = true;
    _lights(_at(finger));
  }

  void release(Offset finger) {
    move(finger);
    final row = _row;
    cancel();
    row?.widget.run();
  }

  void cancel() {
    _row?._mark(under: false);
    _row = null;
  }

  static void keepTouch(BuildContext context, int pointer) {
    void visit(Element navigator) {
      Listener? found;
      void look(Element element) {
        if (found != null) return;
        if (element.widget case final Listener listener) {
          found = listener;
        } else {
          element.visitChildElements(look);
        }
      }

      navigator.visitChildElements(look);
      found?.onPointerUp?.call(PointerUpEvent(pointer: pointer));
    }

    context.visitAncestorElements((element) {
      if (element.widget is Navigator) visit(element);
      return true;
    });
  }
}
