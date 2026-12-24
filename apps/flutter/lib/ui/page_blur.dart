import 'dart:ui' as ui;

import 'package:flutter/widgets.dart';

import 'access_scope.dart';

class PageBlur extends StatelessWidget {
  const PageBlur(this.strength, {required this.child, super.key});
  final double strength;
  final Widget child;

  @override
  Widget build(BuildContext context) =>
      strength <= 0 || AccessScope.opaque(context)
      ? child
      : BackdropFilter(
          filter: ui.ImageFilter.blur(sigmaX: strength, sigmaY: strength),
          child: child,
        );
}
