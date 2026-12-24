import 'package:flutter/widgets.dart';

import '../focus/palette.dart';
import '../focus/profile.dart';
import '../reading_session.dart';

class PageAir extends StatelessWidget {
  const PageAir(
    this.r,
    this.profile, {
    required this.dims,
    required this.child,
    super.key,
  });
  final bool dims;
  final ReadingSession r;
  final FocusProfile profile;
  final Widget child;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([r, profile]),
    child: child,
    builder: (context, child) => ExtraDim(
      r.focus || !dims ? 100 : profile.collection.pageBrightness,
      child: child!,
    ),
  );
}
