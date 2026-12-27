import 'package:material_ui/material_ui.dart';

import '../kit.dart';

class DockDown extends ValueNotifier<double> {
  DockDown() : super(0);
  bool _gone = false;

  void rest() => WidgetsBinding.instance.addPostFrameCallback((_) {
    if (!_gone) value = 0;
  });

  @override
  void dispose() {
    _gone = true;
    super.dispose();
  }
}

class DockPush extends InheritedWidget {
  const DockPush(this.down, {required super.child, super.key});
  final DockDown down;

  static DockDown? of(BuildContext context) =>
      context.getInheritedWidgetOfExactType<DockPush>()?.down;

  @override
  bool updateShouldNotify(DockPush old) => down != old.down;
}

mixin PushesDock<T extends StatefulWidget> on State<T>, TickerProvider {
  static const _covers = Duration(milliseconds: 300);
  static const _ahead = 1.5;
  late final AnimationController rise = AnimationController.unbounded(
    vsync: this,
  )..addListener(_push);
  late final _opening = AnimationController(vsync: this, duration: _covers)
    ..addStatusListener((status) {
      if (status == AnimationStatus.completed) _tell(0);
    });

  Rect lifted(double amount);
  Rect get dock;

  DockDown? _under;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _under = DockPush.of(context);
  }

  void _tell(double down) => _under?.value = down;

  void _push() {
    if (_opening.isAnimating) return;
    final up = rise.value;
    _tell(up <= 0 ? 0 : (lifted(up).bottom - dock.bottom) * _ahead);
  }

  void takeHold() {
    _opening.stop();
    rise.stop();
  }

  void letGo() => rise.animateTo(
    0,
    duration: motion(context, 245),
    curve: Curves.easeOutCubic,
  );

  void leaveOpen() {
    if (rise.value > 0) _opening.forward(from: 0);
  }

  @override
  void dispose() {
    _under?.rest();
    _opening.dispose();
    rise.dispose();
    super.dispose();
  }
}
