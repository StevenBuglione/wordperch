import 'package:cupertino_ui/cupertino_ui.dart' show CupertinoPageRoute;
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/ground.dart';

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
  if (tone == Tones.phoneDark && (elevated || inSettingsSheet(context))) {
    return const Color(0xff2c2c2e);
  }
  return tone.raised;
}

Widget settingsBounds(Widget page) => Padding(
  padding: const EdgeInsets.only(top: 10),
  child: ClipRRect(
    borderRadius: const BorderRadius.vertical(top: Radius.circular(32)),
    child: page,
  ),
);

class SettingsDetail<T> extends CupertinoPageRoute<T> {
  SettingsDetail({
    required super.builder,
    required this.reduced,
    this.sheet = true,
    super.settings,
    super.title,
  });

  final bool reduced, sheet;
  @override
  Duration get transitionDuration =>
      reduced ? Duration.zero : const Duration(milliseconds: 320);

  @override
  Widget buildContent(BuildContext context) => !sheet
      ? ToneGround(Tones.of(context).canvas, child: super.buildContent(context))
      : SafeArea(
          bottom: false,
          child: settingsBounds(super.buildContent(context)),
        );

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
        FadeTransition(
          opacity: animation,
          child: const ColoredBox(color: Colors.black),
        ),
        content,
      ],
    );
  }
}
