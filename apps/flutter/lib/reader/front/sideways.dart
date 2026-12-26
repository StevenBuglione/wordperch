import 'package:flutter/widgets.dart';

import '../../ui/motion.dart';

class SidewaysPlaces extends ChangeNotifier {
  final _places = <Object, double>{};

  double operator [](Object shelf) => _places[shelf] ?? 0;
  void operator []=(Object shelf, double place) => _places[shelf] = place;

  void startAgain() {
    _places.clear();
    notifyListeners();
  }
}

class SidewaysScope extends InheritedWidget {
  const SidewaysScope(this.places, {required super.child, super.key});
  final SidewaysPlaces places;

  static SidewaysPlaces? maybeOf(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<SidewaysScope>()?.places;

  @override
  bool updateShouldNotify(SidewaysScope old) => places != old.places;
}

class SidewaysShelf extends StatefulWidget {
  const SidewaysShelf(
    this.shelf, {
    required this.padding,
    required this.child,
    this.physics,
    super.key,
  });
  final Object shelf;
  final EdgeInsets padding;
  final ScrollPhysics? physics;
  final Widget child;

  @override
  State<SidewaysShelf> createState() => _SidewaysShelfState();
}

class _SidewaysShelfState extends State<SidewaysShelf> {
  SidewaysPlaces? _places;
  ScrollController? _scroll;
  bool _returning = false;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final places = SidewaysScope.maybeOf(context);
    if (places != _places) {
      _places?.removeListener(_startAgain);
      _places = places?..addListener(_startAgain);
    }
    _scroll ??= ScrollController(
      initialScrollOffset: places?[widget.shelf] ?? 0,
      keepScrollOffset: places == null,
    )..addListener(_keep);
  }

  void _keep() {
    if (!_returning) _places?[widget.shelf] = _scroll!.offset;
  }

  Future<void> _startAgain() async {
    final scroll = _scroll!;
    if (!scroll.hasClients || scroll.offset == 0) return;
    final time = motion(context, 480);
    if (time == Duration.zero) return scroll.jumpTo(0);
    _returning = true;
    await scroll.animateTo(0, duration: time, curve: Curves.easeOutQuart);
    _returning = false;
  }

  @override
  void dispose() {
    _places?.removeListener(_startAgain);
    _scroll?.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => SingleChildScrollView(
    controller: _scroll,
    scrollDirection: Axis.horizontal,
    clipBehavior: Clip.none,
    physics: widget.physics,
    padding: widget.padding,
    child: widget.child,
  );
}
