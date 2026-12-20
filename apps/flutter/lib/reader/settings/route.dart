import 'package:flutter/cupertino.dart' show CupertinoPageRoute;
import 'package:flutter/material.dart';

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
      ? super.buildContent(context)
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
