import '../ui/wp_glyph.dart';
import 'package:flutter/material.dart';
import '../domain/personalization.dart';
import '../kit.dart';
import 'components.dart';
import 'destinations.dart';
import 'i18n/language.dart';

/// Shared tab order with a side rail for a short phone, a bottom dock on
/// portrait phones and a compact top bar everywhere else.
class PrimaryBar extends StatelessWidget {
  const PrimaryBar({
    super.key,
    required this.prefs,
    required this.selected,
    required this.select,
    required this.homeTab,
    required this.notebookTab,
    required this.chats,
    this.ask,
    this.resume,
  });
  final Personalization prefs;
  final Destination? selected;
  final ValueChanged<Destination> select;
  final FocusNode homeTab, notebookTab;
  final bool chats;
  final Widget? ask, resume;

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final tabs = Destination.visible(prefs, phone: d.mobile, chats: chats);
    final current = selected == null
        ? null
        : tabs.contains(selected)
        ? selected
        : Destination.library;
    final labels = prefs.enabled('labels');
    final tones = Tones.of(context);
    Widget item(Destination dest, {bool tight = false}) {
      final on = dest == current;
      final title = dest.title(context.words);
      final size = d.couch ? 25.0 : 16.0;
      final small = d.mobile;
      final showText = labels && !tight;
      final ink = on ? white : muted;
      return Semantics(
        selected: on,
        child: Press(
          title,
          () => select(dest),
          AnimatedContainer(
            duration: motion(context, 210),
            curve: curve,
            alignment: Alignment.center,
            width: small
                ? null
                : d.couch
                ? (showText ? 148 : 86)
                : !showText
                ? 48
                : d.w < 840
                ? 80
                : 102,
            height: small
                ? (labels ? 54 : 46)
                : d.couch
                ? 64
                : 46,
            padding: EdgeInsets.symmetric(horizontal: small ? 1 : 4),
            decoration: pane(
              fill: on
                  ? tones.ink.withValues(
                      alpha: AccessScope.opaque(context) ? 0.25 : 0.17,
                    )
                  : Colors.transparent,
            ),
            child: small
                ? Column(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      WpGlyph(
                        dest.icon,
                        size: labels ? 21 : 23,
                        color: tones.resolve(ink),
                      ),
                      if (labels) ...[
                        gap(3),
                        FittedBox(
                          fit: BoxFit.scaleDown,
                          child: text(
                            title,
                            d.short || d.w < 356 ? 11 : 12,
                            color: ink,
                            bold: on,
                            lines: 1,
                          ),
                        ),
                      ],
                    ],
                  )
                : showText
                ? FittedBox(
                    fit: BoxFit.scaleDown,
                    child: text(title, size, bold: on, color: ink, lines: 1),
                  )
                : WpGlyph(
                    dest.icon,
                    size: d.couch ? 30 : 22,
                    color: tones.resolve(ink),
                  ),
          ),
          first: d.couch && on,
          focusNode: !d.couch
              ? null
              : switch (dest) {
                  Destination.home => homeTab,
                  Destination.notebook => notebookTab,
                  _ => null,
                },
        ),
      );
    }

    Widget shell(Widget child) => DecoratedBox(
      decoration: pane(
        fill: AccessScope.opaque(context)
            ? tones.raised
            : Color.alphaBlend(tones.ink.withValues(alpha: .075), tones.canvas),
        line: tones.ink.withValues(alpha: .25),
      ),
      child: Padding(padding: const EdgeInsets.all(5), child: child),
    );
    if (d.short) {
      return Center(
        child: SingleChildScrollView(
          child: SizedBox(
            width: 70,
            child: shell(
              Column(
                mainAxisSize: MainAxisSize.min,
                spacing: 4,
                children: [for (final tab in tabs) item(tab)],
              ),
            ),
          ),
        ),
      );
    }
    if (d.mobile) {
      return Padding(
        padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 6),
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 436),
          child: shell(
            Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                ?resume,
                Row(
                  children: [
                    for (final tab in tabs) Expanded(child: item(tab)),
                  ],
                ),
              ],
            ),
          ),
        ),
      );
    }
    return LayoutBuilder(
      builder: (context, limits) {
        final tight =
            !d.couch &&
            (d.w < 620 || MediaQuery.textScalerOf(context).scale(1) > 1.4);
        return FittedBox(
          fit: BoxFit.scaleDown,
          child: shell(
            Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                for (final tab in tabs) item(tab, tight: tight),
                ?ask,
              ],
            ),
          ),
        );
      },
    );
  }
}

class AccountBadge extends StatelessWidget {
  const AccountBadge(this.name, this.open, {super.key});
  final String name;
  final VoidCallback open;
  @override
  Widget build(BuildContext context) {
    final size = displayOf(context).couch ? 62.0 : 44.0;
    final letter = name.trim().characters.firstOrNull;
    return Press(
      context.words.settingsAccount,
      open,
      Container(
        width: size,
        height: size,
        alignment: Alignment.center,
        decoration: pane(fill: Tones.of(context).surface(context)),
        child: letter == null
            ? const WpGlyph(Icons.person_outline)
            : text(letter.toUpperCase(), size * .4, bold: true, lines: 1),
      ),
    );
  }
}
