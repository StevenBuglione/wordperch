import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/glass_submenu.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import 'account_action.dart';

class PhoneAccountMenu extends StatelessWidget {
  const PhoneAccountMenu(this.name, {super.key});
  final String name;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final tones = Tones.of(context);
    Widget panel(bool quick, VoidCallback change) {
      final rows = quick
          ? [
              (
                w.settingsSectionReading,
                Icons.menu_book_rounded,
                AccountAction.reading,
              ),
              (w.settingsSectionVoice, Icons.headphones, AccountAction.voice),
              (w.settingsAccount, Icons.person_outline, AccountAction.account),
            ]
          : [
              (
                w.notesRecentTitle,
                Icons.edit_note_outlined,
                AccountAction.notes,
              ),
              (w.clientReadingActivity, Icons.history, AccountAction.activity),
              (
                w.settingsTitle,
                Icons.settings_outlined,
                AccountAction.settings,
              ),
            ];
      return Padding(
        padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 6),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Row(
              children: [
                if (quick)
                  circle(w.commonBack, Icons.chevron_left, change, flat: true)
                else
                  const SizedBox(width: 10),
                Expanded(
                  child: Semantics(
                    header: true,
                    child: text(
                      quick ? w.settingsTitle : w.settingsAccount,
                      20,
                      bold: true,
                      tracking: -.5,
                    ),
                  ),
                ),
                if (!quick)
                  Tooltip(
                    message: w.appTabInbox,
                    child: circle(
                      w.appTabInbox,
                      Icons.notifications_none_rounded,
                      () => Navigator.pop(context, AccountAction.inbox),
                      flat: true,
                    ),
                  ),
                if (!quick)
                  Tooltip(
                    message: w.settingsQuickMenu,
                    child: circle(
                      w.settingsQuickMenu,
                      Icons.tune,
                      change,
                      flat: true,
                    ),
                  ),
              ],
            ),
            for (final (i, (label, icon, action)) in rows.indexed) ...[
              if (i != 0)
                Divider(
                  indent: 43,
                  endIndent: 10,
                  height: .6,
                  color: tones.ink.withValues(alpha: .15),
                ),
              Press(
                label,
                () => Navigator.pop(context, action),
                Container(
                  constraints: const BoxConstraints(minHeight: 45),
                  padding: const EdgeInsets.symmetric(
                    horizontal: 10,
                    vertical: 6,
                  ),
                  child: Row(
                    spacing: 12,
                    children: [
                      WpGlyph(icon, size: 20, color: tones.ink),
                      Expanded(child: text(label, 16, tracking: -.3)),
                      WpGlyph(
                        Icons.chevron_right,
                        size: 14,
                        color: tones.secondary,
                      ),
                    ],
                  ),
                ),
                radius: 14,
              ),
            ],
            if (!quick) ...[
              Divider(height: 5, color: tones.ink.withValues(alpha: .2)),
              Row(
                children: [
                  const SizedBox(width: 10),
                  Expanded(child: text(name, 14, color: muted, lines: 1)),
                  const SizedBox(width: 8),
                  Flexible(
                    child: Press(
                      w.settingsSignOut,
                      () => Navigator.pop(context, AccountAction.exit),
                      Container(
                        constraints: const BoxConstraints(
                          minHeight: 44,
                          minWidth: 44,
                        ),
                        padding: const EdgeInsets.symmetric(
                          horizontal: 10,
                          vertical: 4,
                        ),
                        alignment: AlignmentDirectional.centerEnd,
                        child: text(
                          w.settingsSignOut,
                          16,
                          tracking: -.3,
                          align: TextAlign.end,
                        ),
                      ),
                      radius: 14,
                    ),
                  ),
                ],
              ),
            ],
          ],
        ),
      );
    }

    return GlassSubmenu(
      menu: (open) => panel(false, open),
      shortcuts: (back) => panel(true, back),
    );
  }
}
