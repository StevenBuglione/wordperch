import '../ui/tab_face.dart';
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
    final labels = prefs.enabled('labels', fallback: !d.mobile);
    final tones = Tones.of(context);
    Widget item(Destination dest, {bool tight = false}) {
      final on = dest == current;
      final title = dest.title(context.words);
      final face = d.mobile && labels
          ? SizedBox(
              height: 54,
              child: Column(
                mainAxisAlignment: MainAxisAlignment.center,
                children: [
                  WpGlyph(
                    dest.icon,
                    size: 21,
                    color: on ? tones.ink : tones.secondary,
                  ),
                  gap(3),
                  FittedBox(
                    fit: BoxFit.scaleDown,
                    child: text(
                      title,
                      12,
                      color: on ? white : muted,
                      bold: on,
                      lines: 1,
                    ),
                  ),
                ],
              ),
            )
          : !d.mobile && labels && !tight
          ? TabText(d, title, on)
          : TabIcon(dest.icon, on, d.short);
      return Semantics(
        selected: on,
        child: Press(
          title,
          () => select(dest),
          ConstrainedBox(
            constraints: const BoxConstraints(minHeight: 44),
            child: face,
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

    if (d.short) {
      return Center(
        child: SingleChildScrollView(
          child: SizedBox(
            width: 68,
            child: Column(
              mainAxisSize: MainAxisSize.min,
              spacing: 4,
              children: [for (final tab in tabs) item(tab)],
            ),
          ),
        ),
      );
    }
    if (d.mobile) {
      return Padding(
        padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 5),
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 376),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              ?resume,
              Row(
                mainAxisAlignment: MainAxisAlignment.spaceEvenly,
                children: [for (final tab in tabs) Flexible(child: item(tab))],
              ),
            ],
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
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              for (final tab in tabs) item(tab, tight: tight),
              ?ask,
            ],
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
