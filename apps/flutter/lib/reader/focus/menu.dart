import 'dart:ui' show ImageFilter;
import 'package:flutter/material.dart';
import '../../kit.dart';
import '../i18n/language.dart';
import '../reading_session.dart';

/// More drops from the header. Display stays attached to the lower tools.
/// Back first dismisses the list of choices, then the menu.
Future<void> focusMenu(
  BuildContext context,
  ReadingSession reader, {
  required bool more,
  bool tv = false,
  required EdgeInsets inset,
}) {
  final solid = AccessScope.opaque(context);
  final duration = motion(context, 160);
  return showGeneralDialog<void>(
    context: context,
    barrierDismissible: true,
    barrierLabel: MaterialLocalizations.of(context).modalBarrierDismissLabel,
    barrierColor: base.withValues(alpha: .42),
    transitionDuration: duration,
    transitionBuilder: (c, a, _, child) => FadeTransition(
      opacity: a,
      child: ScaleTransition(
        scale: Tween(
          begin: .78,
          end: 1.0,
        ).animate(CurvedAnimation(parent: a, curve: Curves.easeOutCubic)),
        alignment: more && !tv ? Alignment.topRight : Alignment.bottomRight,
        child: child,
      ),
    ),
    pageBuilder: (c, _, _) => GestureDetector(
      behavior: HitTestBehavior.opaque,
      excludeFromSemantics: true,
      onTap: () => Navigator.pop(c),
      child: SafeArea(
        child: Padding(
          padding: inset,
          child: Align(
            alignment: more && !tv ? Alignment.topRight : Alignment.bottomRight,
            child: ToneScope(
              Tones.dark,
              child: _Menu(reader, more, solid, duration, tv),
            ),
          ),
        ),
      ),
    ),
  );
}

typedef _Row = ({
  String title,
  String value,
  Map<String, String> options,
  String selected,
});

class _Menu extends StatefulWidget {
  const _Menu(this.reader, this.more, this.solid, this.duration, this.tv);
  final bool tv;
  final ReadingSession reader;
  final bool more, solid;
  final Duration duration;
  @override
  State<_Menu> createState() => _MenuState();
}

class _MenuState extends State<_Menu> {
  String? open, last;
  double pull = 0;
  @override
  Widget build(BuildContext context) {
    final r = widget.reader, w = context.words;
    return ListenableBuilder(
      listenable: r,
      builder: (c, _) {
        final look = r.look;
        _Row row(
          String title,
          String selected,
          Map<String, String> options, {
          String? label,
        }) => (
          title: title,
          value: label ?? options[selected]!,
          options: options,
          selected: selected,
        );
        _Row toggle(String title, bool enabled) => row(
          title,
          enabled ? 'on' : 'off',
          {'on': w.commonOn, 'off': w.commonOff},
        );
        final themes = {
          'night': w.readerThemeNight,
          'graphite': w.readerThemeGraphite,
          'sepia': w.readerThemeSepia,
          'paper': w.readerThemePaper,
        };
        final theme = look.get('theme');
        final rows = widget.more
            ? <String, _Row>{
                'focusWpm': row(w.readerSpeed, '${r.wpm}', {
                  for (final speed in look.speeds)
                    '$speed': w.readerWordsAMinute(speed, speed),
                }, label: w.readerWpm(r.wpm)),
                if (!r.playback.sentences)
                  'focusVoice': toggle(w.readerReadAloud, look.focusVoice),
                'focusPause': toggle(w.readerPausePunctuation, look.linger),
              }
            : <String, _Row>{
                'focusFont': row(
                  w.readerTypeface,
                  look.focusSerif ? 'serif' : 'inter',
                  {'inter': 'Inter', 'serif': 'Newsreader'},
                ),
                'focusWords': row(w.readerWordsAtOnce, '${look.words}', {
                  '1': w.readerOne,
                  '2': w.readerTwo,
                  '3': w.readerThree,
                }, label: '${look.words}'),
                'theme': row(
                  w.readerTheme,
                  themes.containsKey(theme) ? theme! : 'night',
                  themes,
                ),
              };
        final key = open;
        final active = rows[key];
        final content = Column(
          key: ValueKey(key),
          mainAxisSize: MainAxisSize.min,
          children: [
            if (active == null)
              for (final entry in rows.entries)
                _Line(
                  entry.value.title,
                  () => setState(() => open = last = entry.key),
                  tv: widget.tv,
                  first: entry.key == (last ?? rows.keys.first),
                  value: entry.value.value,
                )
            else ...[
              _Line(
                active.title,
                () => setState(() => open = null),
                back: true,
                tv: widget.tv,
                first: true,
              ),
              const Divider(height: 1, color: glass, indent: 14, endIndent: 14),
              for (final choice in active.options.entries)
                _Line(
                  choice.value,
                  () => r.adjust(key!, choice.key),
                  tv: widget.tv,
                  checked: active.selected == choice.key,
                ),
            ],
          ],
        );
        return PopScope(
          canPop: active == null,
          onPopInvokedWithResult: (popped, _) {
            if (!popped && mounted) setState(() => open = null);
          },
          child: GestureDetector(
            onTap: () {},
            onVerticalDragStart: (_) => pull = 0,
            onVerticalDragUpdate: (e) => pull += e.delta.dy,
            onVerticalDragEnd: (_) {
              if (pull > 48) Navigator.pop(c);
            },
            child: ClipRRect(
              borderRadius: BorderRadius.circular(24),
              child: BackdropFilter(
                enabled: !widget.solid,
                filter: ImageFilter.blur(sigmaX: 22, sigmaY: 22),
                child: Material(
                  color: widget.solid
                      ? Tones.dark.raised
                      : const Color(0xd9272729),
                  child: ConstrainedBox(
                    constraints: BoxConstraints(
                      maxWidth: widget.tv ? 550 : 320,
                      maxHeight: widget.tv ? 610 : 490,
                    ),
                    child: SingleChildScrollView(
                      padding: EdgeInsets.symmetric(
                        vertical: 6,
                        horizontal: widget.tv ? 14 : 6,
                      ),
                      child: AnimatedSize(
                        duration: widget.duration,
                        child: AnimatedSwitcher(
                          duration: widget.duration,
                          child: content,
                        ),
                      ),
                    ),
                  ),
                ),
              ),
            ),
          ),
        );
      },
    );
  }
}

class _Line extends StatelessWidget {
  const _Line(
    this.title,
    this.run, {
    this.value,
    this.back = false,
    this.checked,
    this.tv = false,
    this.first = false,
  });
  final String title;
  final VoidCallback run;
  final String? value;
  final bool back, tv, first;
  final bool? checked;
  @override
  Widget build(BuildContext context) => Semantics(
    selected: checked,
    child: Padding(
      padding: EdgeInsets.symmetric(vertical: tv ? 3 : 0),
      child: Press(
        value == null ? title : '$title, $value',
        run,
        Builder(
          builder: (c) {
            final filled = tv && Focus.of(c).hasPrimaryFocus;
            final ink = filled ? base : white;
            final secondary = filled ? base : muted;
            return DecoratedBox(
              decoration: BoxDecoration(
                borderRadius: BorderRadius.circular(16),
                color: filled ? white : Colors.transparent,
              ),
              child: ConstrainedBox(
                constraints: BoxConstraints(minHeight: tv ? 64 : 48),
                child: Padding(
                  padding: EdgeInsets.symmetric(
                    horizontal: tv ? 22 : 12,
                    vertical: 8,
                  ),
                  child: Row(
                    children: [
                      if (back || checked != null) ...[
                        SizedBox(
                          width: tv ? 31 : 22,
                          child: back
                              ? Icon(
                                  Icons.chevron_left,
                                  color: ink,
                                  size: tv ? 30 : 24,
                                )
                              : checked == true
                              ? Icon(
                                  Icons.check,
                                  color: ink,
                                  size: tv ? 28 : 20,
                                )
                              : null,
                        ),
                        gap(6),
                      ],
                      Expanded(
                        child: text(
                          title,
                          tv ? 28 : 16,
                          color: ink,
                          bold: back || filled,
                          lines: 2,
                        ),
                      ),
                      if (value != null) ...[
                        gap(8),
                        ConstrainedBox(
                          constraints: BoxConstraints(maxWidth: tv ? 190 : 126),
                          child: text(
                            value!,
                            tv ? 28 : 15,
                            color: secondary,
                            lines: 1,
                          ),
                        ),
                        gap(4),
                        Icon(
                          Icons.chevron_right,
                          color: secondary,
                          size: tv ? 28 : 19,
                        ),
                      ],
                    ],
                  ),
                ),
              ),
            );
          },
        ),
        radius: 16,
        solidFocus: tv,
        first: tv && first,
      ),
    ),
  );
}
