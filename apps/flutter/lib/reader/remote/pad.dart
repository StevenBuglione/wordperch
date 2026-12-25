import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/haptics.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import 'desk.dart';

class RemotePad extends StatelessWidget {
  const RemotePad(this.desk, {super.key});
  final RemoteDesk desk;

  static const _span = 350.0, _wide = 236.0, _ok = 88.0, _key = 60.0;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return SizedBox(
      width: _span,
      height: _wide,
      child: Stack(
        children: [
          Align(
            child: GlassSurface(
              radius: _wide / 2,
              child: SizedBox.square(
                dimension: _wide,
                child: Stack(
                  children: [
                    _arrow(Alignment.topCenter, w.withTvUp, 'up'),
                    _arrow(Alignment.bottomCenter, w.withTvDown, 'down'),
                    _arrow(Alignment.centerLeft, w.withTvLeft, 'left'),
                    _arrow(Alignment.centerRight, w.withTvRight, 'right'),
                    Center(child: _middle(context, w.withTvOk)),
                  ],
                ),
              ),
            ),
          ),
          Align(
            alignment: Alignment.bottomLeft,
            child: _round(context, w.withTvBack, Icons.arrow_back, 'back'),
          ),
          Align(
            alignment: Alignment.bottomRight,
            child: _round(context, w.withTvHome, Icons.home_outlined, 'home'),
          ),
        ],
      ),
    );
  }

  Widget _arrow(Alignment at, String label, String key) {
    final along = at.x == 0;
    return Align(
      alignment: at,
      child: _Repeats(
        label,
        () => _press(key),
        SizedBox(
          width: along ? _ok : (_wide - _ok) / 2,
          height: along ? (_wide - _ok) / 2 : _ok,
          child: Center(
            child: Builder(
              builder: (context) => WpGlyph(
                switch (key) {
                  'up' => Icons.keyboard_arrow_up,
                  'down' => Icons.keyboard_arrow_down,
                  'left' => Icons.chevron_left,
                  _ => Icons.chevron_right,
                },
                size: 32,
                color: Tones.of(context).ink,
              ),
            ),
          ),
        ),
      ),
    );
  }

  void _press(String key) {
    Haptics.press();
    unawaited(desk.send('key:$key'));
  }

  Widget _middle(BuildContext context, String label) {
    final ink = Tones.of(context).ink;
    return Press(
      label,
      () => _press('ok'),
      Container(
        width: _ok,
        height: _ok,
        alignment: Alignment.center,
        decoration: BoxDecoration(
          shape: BoxShape.circle,
          color: ink.withValues(alpha: .12),
        ),
        child: Text(
          label,
          style: type(20, weight: FontWeight.w600, color: ink),
        ),
      ),
      radius: _ok / 2,
      onLongPress: () => _press('hold'),
    );
  }

  Widget _round(
    BuildContext context,
    String label,
    IconData icon,
    String key,
  ) => GlassSurface(
    child: Press(
      label,
      () => _press(key),
      SizedBox.square(
        dimension: _key,
        child: Center(
          child: WpGlyph(icon, size: 24, color: Tones.of(context).ink),
        ),
      ),
    ),
  );
}

class _Repeats extends StatefulWidget {
  const _Repeats(this.label, this.run, this.child);
  final String label;
  final VoidCallback run;
  final Widget child;

  @override
  State<_Repeats> createState() => _RepeatsState();
}

class _RepeatsState extends State<_Repeats> {
  static const _slowest = 340, _fastest = 220;
  Timer? _next;
  int _count = 0;

  void _again() {
    widget.run();
    _count++;
    _next = Timer(
      Duration(milliseconds: math.max(_fastest, _slowest - _count * 34)),
      _again,
    );
  }

  void _stop() {
    _next?.cancel();
    _next = null;
    _count = 0;
  }

  @override
  void dispose() {
    _stop();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => Listener(
    onPointerUp: (_) => _stop(),
    onPointerCancel: (_) => _stop(),
    child: Press(
      widget.label,
      widget.run,
      widget.child,
      radius: 32,
      onLongPress: _again,
    ),
  );
}
