import 'dart:ui' show ImageFilter;

import 'package:flutter/material.dart';

import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/glass_menu.dart';
import '../../ui/wp_glyph.dart';
import '../device_style.dart';
import '../i18n/language.dart';
import '../reading_session.dart';
import 'menu_rows.dart';

typedef PlayerAction = (String, VoidCallback);

Future<void> focusMenu(
  BuildContext context,
  ReadingSession reader, {
  required bool more,
  bool tv = false,
  String? initial,
  List<PlayerAction>? actions,
  Future<List<PlayerAction>>? extensions,
  required EdgeInsets inset,
}) {
  final solid = AccessScope.opaque(context);
  final device = displayOf(context);
  final tones = device.mobile && !device.short ? Tones.of(context) : Tones.dark;
  final duration = motion(context, 160);
  if (!tv && device.readerChrome && actions == null) {
    return showGlassPopover<VoidCallback>(
      context,
      dismiss: context.words.commonClose,
      origin: more && initial == null
          ? AlignmentDirectional.topEnd
          : AlignmentDirectional.bottomEnd,
      width: MediaQuery.textScalerOf(context).scale(16) > 21 ? 356 : 292,
      builder: (_) => _Menu(
        reader,
        more,
        solid,
        duration,
        false,
        null,
        extensions,
        embedded: true,
        initial: initial,
      ),
    ).then((picked) {
      if (context.mounted) picked?.call();
    });
  }
  return showGeneralDialog<VoidCallback>(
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
              tones,
              child: _Menu(
                reader,
                more,
                solid,
                duration,
                tv,
                actions,
                extensions,
              ),
            ),
          ),
        ),
      ),
    ),
  ).then((picked) {
    if (context.mounted) picked?.call();
  });
}

class _Menu extends StatefulWidget {
  const _Menu(
    this.reader,
    this.more,
    this.solid,
    this.duration,
    this.tv,
    this.actions,
    this.extensions, {
    this.embedded = false,
    this.initial,
  });
  final bool embedded;
  final String? initial;
  final List<PlayerAction>? actions;
  final Future<List<PlayerAction>>? extensions;
  final bool tv;
  final ReadingSession reader;
  final bool more, solid;
  final Duration duration;
  @override
  State<_Menu> createState() => _MenuState();
}

class _MenuState extends State<_Menu> {
  late String? open = widget.initial;
  String? last;
  double pull = 0;
  @override
  Widget build(BuildContext context) {
    final r = widget.reader, w = context.words;
    return ListenableBuilder(
      listenable: r,
      builder: (c, _) {
        final rows = menuRows(
          r,
          w,
          typeface: focusTypeface(context, r.look),
          more: widget.more,
          page: widget.actions != null,
        );
        if (r.listening && !widget.more) {
          rows.removeWhere((key, _) => key != 'theme');
        }
        final key = open;
        final active = rows[key];
        final content = Column(
          key: ValueKey(key),
          mainAxisSize: MainAxisSize.min,
          children: [
            if (active == null) ...[
              for (final entry in rows.entries)
                _Line(
                  entry.value.title,
                  () => setState(() => open = last = entry.key),
                  tv: widget.tv,
                  first: entry.key == (last ?? rows.keys.first),
                  value: entry.value.value,
                ),
              if (widget.actions case final actions?)
                for (final (index, action) in actions.indexed)
                  _Line(
                    action.$1,
                    () => Navigator.pop(c, action.$2),
                    tv: widget.tv,
                    first: rows.isEmpty && index == 0,
                  ),
              if (widget.extensions case final extensions?)
                FutureBuilder(
                  future: extensions,
                  builder: (c, snapshot) => Column(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      for (final (title, run)
                          in snapshot.data ?? const <PlayerAction>[])
                        _Line(
                          title,
                          () => Navigator.pop(c, run),
                          tv: widget.tv,
                        ),
                    ],
                  ),
                ),
            ] else ...[
              if (widget.initial == null)
                _Line(
                  active.title,
                  () => setState(() => open = null),
                  back: true,
                  tv: widget.tv,
                  first: true,
                ),
              if (widget.initial == null)
                const Divider(
                  height: 1,
                  color: glass,
                  indent: 14,
                  endIndent: 14,
                ),
              if (key == 'spacing')
                for (final group in layoutChoices(r, w).entries) ...[
                  Align(
                    alignment: Alignment.centerLeft,
                    child: Padding(
                      padding: const EdgeInsets.fromLTRB(22, 18, 22, 6),
                      child: Semantics(
                        header: true,
                        child: text(group.value.$1, 24, color: muted),
                      ),
                    ),
                  ),
                  for (final item in group.value.$3.entries)
                    _Line(
                      item.value,
                      () => r.adjust(group.key, item.key),
                      tv: widget.tv,
                      checked: group.value.$2 == item.key,
                    ),
                ]
              else
                for (final choice in active.options.entries)
                  _Line(
                    choice.value,
                    () {
                      r.adjust(key!, choice.key);
                      if (widget.initial != null) Navigator.pop(c);
                    },
                    tv: widget.tv,
                    checked: active.selected == choice.key,
                  ),
            ],
          ],
        );
        final fromSpeed = widget.initial != null;
        if (widget.embedded) {
          return PopScope(
            canPop: active == null || fromSpeed,
            onPopInvokedWithResult: (popped, _) {
              if (!popped && mounted) setState(() => open = null);
            },
            child: widget.duration == Duration.zero
                ? content
                : AnimatedSize(
                    duration: widget.duration,
                    curve: curve,
                    alignment: widget.more && !fromSpeed
                        ? Alignment.topRight
                        : Alignment.bottomRight,
                    child: content,
                  ),
          );
        }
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
            child: _MenuSurface(
              solid: widget.solid,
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
                  child: widget.duration == Duration.zero
                      ? content
                      : AnimatedSize(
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
                              ? WpGlyph(
                                  Icons.chevron_left,
                                  color: ink,
                                  size: tv ? 30 : 24,
                                )
                              : checked == true
                              ? WpGlyph(
                                  Icons.check,
                                  color: ink,
                                  size: tv ? 28 : 20,
                                )
                              : null,
                        ),
                        gap(6),
                      ],
                      if (!tv &&
                          value != null &&
                          MediaQuery.textScalerOf(c).scale(16) > 21) ...[
                        Expanded(
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              text(title, 16, color: ink),
                              text(value!, 14, color: secondary),
                            ],
                          ),
                        ),
                        const WpGlyph(Icons.chevron_right, size: 19),
                      ] else ...[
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
                            constraints: BoxConstraints(
                              maxWidth: tv ? 190 : 126,
                            ),
                            child: text(
                              value!,
                              tv ? 28 : 15,
                              color: secondary,
                              lines: 1,
                            ),
                          ),
                          gap(4),
                          WpGlyph(
                            Icons.chevron_right,
                            color: secondary,
                            size: tv ? 28 : 19,
                          ),
                        ],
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

class _MenuSurface extends StatelessWidget {
  const _MenuSurface({required this.solid, required this.child});
  final bool solid;
  final Widget child;
  @override
  Widget build(BuildContext context) {
    final device = displayOf(context);
    if (device.mobile && !device.short) {
      return GlassSurface(
        radius: 24,
        child: Material(type: MaterialType.transparency, child: child),
      );
    }
    return ClipRRect(
      borderRadius: BorderRadius.circular(24),
      child: BackdropFilter(
        enabled: !solid,
        filter: ImageFilter.blur(sigmaX: 22, sigmaY: 22),
        child: Material(
          color: solid ? Tones.dark.raised : const Color(0xd9272729),
          child: child,
        ),
      ),
    );
  }
}
