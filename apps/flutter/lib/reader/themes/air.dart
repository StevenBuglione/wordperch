import 'package:flutter/widgets.dart';

import '../focus/palette.dart';
import '../focus/profile.dart';
import '../reading_session.dart';

class PageAir extends StatefulWidget {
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
  State<PageAir> createState() => _PageAirState();
}

class _PageAirState extends State<PageAir> {
  Brightness? _device;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final device = MediaQuery.platformBrightnessOf(context);
    if (_device != null && _device != device) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) widget.r.restyle((_) {});
      });
    }
    _device = device;
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([widget.r, widget.profile]),
    child: widget.child,
    builder: (context, child) => ExtraDim(
      widget.r.focus || !widget.dims
          ? 100
          : widget.profile.collection.pageBrightness,
      child: child!,
    ),
  );
}
