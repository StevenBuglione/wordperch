import 'package:cupertino_ui/cupertino_ui.dart'
    show CupertinoPageTransition, CupertinoRouteTransitionMixin;
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/ground.dart';
import '../../ui/reader_sheet.dart';

bool inSettingsSheet(BuildContext context) {
  final route = ModalRoute.of(context);
  return route is SettingsDetail && route.sheet;
}

bool staysInSettingsSheet(BuildContext context) =>
    inSettingsSheet(context) || ModalRoute.of(context) is ModalBottomSheetRoute;

Color preferenceBackground(BuildContext context, {bool sheet = false}) {
  final tone = Tones.of(context);
  return tone == Tones.phoneDark && (sheet || inSettingsSheet(context))
      ? const Color(0xff1c1c1e)
      : tone.canvas;
}

Color preferenceSurface(BuildContext context, {bool elevated = false}) {
  final tone = Tones.of(context);
  if (tone == Tones.paper) return Colors.white;
  if (tone == Tones.phoneDark) {
    return elevated || inSettingsSheet(context)
        ? const Color(0xff2c2c2e)
        : const Color(0xff242427);
  }
  return tone.raised;
}

Widget settingsBounds(Widget page) => FullSheet(
  child: ClipRSuperellipse(
    borderRadius: const BorderRadius.vertical(
      top: Radius.circular(UiCorner.fullSheet),
    ),
    child: page,
  ),
);

class FullSheet extends InheritedWidget {
  const FullSheet({required super.child, super.key});

  static bool holds(BuildContext context) =>
      context.getInheritedWidgetOfExactType<FullSheet>() != null;

  @override
  bool updateShouldNotify(FullSheet old) => false;
}

class SettingsDetail<T> extends PageRoute<T>
    with CupertinoRouteTransitionMixin<T> {
  SettingsDetail({
    required this.builder,
    required this.reduced,
    this.sheet = true,
    super.settings,
    this.title,
  });

  final WidgetBuilder builder;
  @override
  final String? title;
  final bool reduced, sheet;
  bool _overSheet = false;

  @override
  bool get opaque => !sheet;

  @override
  bool get maintainState => true;

  @override
  Color? get barrierColor => sheet ? null : super.barrierColor;

  @override
  DelegatedTransitionBuilder? get delegatedTransition =>
      CupertinoPageTransition.delegatedTransition;

  @override
  void didChangePrevious(Route<dynamic>? previousRoute) {
    super.didChangePrevious(previousRoute);
    _overSheet =
        previousRoute is ModalBottomSheetRoute ||
        previousRoute is SettingsDetail && previousRoute.sheet;
  }

  @override
  Duration get transitionDuration =>
      reduced ? Duration.zero : const Duration(milliseconds: 320);

  @override
  Widget buildContent(BuildContext context) => !sheet
      ? ToneGround(Tones.of(context).canvas, child: builder(context))
      : SafeArea(bottom: false, child: settingsBounds(builder(context)));

  @override
  Widget buildTransitions(
    BuildContext context,
    Animation<double> animation,
    Animation<double> secondaryAnimation,
    Widget child,
  ) {
    final content = reduced
        ? child
        : super.buildTransitions(context, animation, secondaryAnimation, child);
    if (!sheet) return content;
    return Stack(
      fit: StackFit.expand,
      children: [
        if (!_overSheet)
          FadeTransition(
            opacity: animation,
            child: const ColoredBox(color: sheetBarrier),
          ),
        AnimatedBuilder(
          animation: secondaryAnimation,
          child: content,
          builder: (_, page) =>
              Offstage(offstage: secondaryAnimation.isCompleted, child: page),
        ),
      ],
    );
  }
}
