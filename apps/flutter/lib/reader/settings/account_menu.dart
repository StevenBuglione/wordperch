import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/spoken_barrier.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import 'account_action.dart';

export 'account_action.dart';

Future<AccountAction?> chooseAccountAction(
  BuildContext context,
  String name, {
  required bool tv,
}) {
  return showSpokenPanel<AccountAction>(
    context: context,
    barrierColor: Colors.black38,
    barrierLabel: context.words.commonClose,
    transitionDuration: motion(context, 240),
    transitionBuilder: (c, animation, _, child) {
      final curve = animation.drive(CurveTween(curve: Curves.easeOutCubic));
      return FadeTransition(
        opacity: curve,
        child: ScaleTransition(
          scale: curve.drive(Tween(begin: .91, end: 1.0)),
          alignment: AlignmentDirectional.topEnd.resolve(Directionality.of(c)),
          child: child,
        ),
      );
    },
    pageBuilder: (c, animation, _) => SafeArea(
      child: Align(
        alignment: AlignmentDirectional.topEnd,
        child: Padding(
          padding: EdgeInsetsDirectional.only(
            end: tv ? 58 : 16,
            start: 16,
            top: tv ? 100 : 64,
            bottom: 14,
          ),
          child: Material(
            type: MaterialType.transparency,
            child: SizedBox(
              width: tv ? 530 : 308,
              child: GlassSurface(
                radius: tv ? 38 : 26,
                child: _AccountChoices(name, tv),
              ),
            ),
          ),
        ),
      ),
    ),
  );
}

class _AccountChoices extends StatefulWidget {
  const _AccountChoices(this.name, this.tv);
  final String name;
  final bool tv;
  @override
  State<_AccountChoices> createState() => _Choices();
}

class _Choices extends State<_AccountChoices> {
  bool quick = false;
  @override
  Widget build(BuildContext context) {
    final w = context.words, tv = widget.tv;
    Widget row(
      String label,
      IconData icon,
      AccountAction value, {
      bool first = false,
    }) {
      final item = Press(
        label,
        () => Navigator.pop(context, value),
        Container(
          constraints: BoxConstraints(minHeight: tv ? 78 : 52),
          padding: EdgeInsetsDirectional.only(
            start: tv ? 16 : 8,
            end: 6,
            top: 5,
            bottom: 5,
          ),
          child: Row(
            spacing: tv ? 19 : 12,
            children: [
              WpGlyph(icon, size: tv ? 32 : 21),
              Expanded(
                child: text(
                  label,
                  tv ? 27 : 18,
                  lines: 3,
                  tracking: -.3,
                  phone: PhoneText.body,
                ),
              ),
              if (tv || value != AccountAction.settings || quick)
                WpGlyph(Icons.chevron_right, size: tv ? 24 : 16, color: muted),
            ],
          ),
        ),
        first: first,
        radius: 16,
      );
      return Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          if (!first)
            Divider(
              height: .7,
              indent: 36,
              color: Tones.of(context).ink.withValues(alpha: .13),
            ),
          if (value == AccountAction.settings && !quick && !tv)
            Row(
              children: [
                Expanded(child: item),
                circle(
                  w.settingsQuickMenu,
                  Icons.chevron_right,
                  () => setState(() => quick = true),
                  size: tv ? 66 : 44,
                  flat: true,
                ),
              ],
            )
          else
            item,
        ],
      );
    }

    return PopScope(
      canPop: !quick,
      onPopInvokedWithResult: (didPop, _) {
        if (!didPop && mounted) setState(() => quick = false);
      },
      child: AnimatedSize(
        alignment: AlignmentDirectional.topEnd,
        duration: motion(context, 205),
        curve: Curves.easeOutCubic,
        child: SingleChildScrollView(
          key: ValueKey(quick),
          padding: EdgeInsets.all(tv ? 24 : 14),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Row(
                spacing: 5,
                children: [
                  if (quick)
                    circle(
                      w.commonBack,
                      Icons.chevron_left,
                      () => setState(() => quick = false),
                      flat: true,
                      size: tv ? 60 : 44,
                    ),
                  Expanded(
                    child: Padding(
                      padding: EdgeInsets.all(tv ? 14 : 9),
                      child: Semantics(
                        header: true,
                        child: text(
                          quick ? w.settingsTitle : w.settingsAccount,
                          tv ? 34 : 22,
                          bold: true,
                          lines: 1,
                          tracking: -.6,
                          phone: PhoneText.lead,
                        ),
                      ),
                    ),
                  ),
                  if (!quick)
                    Flexible(
                      child: text(
                        widget.name,
                        tv ? 24 : 15,
                        color: muted,
                        lines: 1,
                      ),
                    ),
                ],
              ),
              if (quick) ...[
                row(
                  w.settingsSectionReading,
                  Icons.menu_book_rounded,
                  AccountAction.reading,
                  first: true,
                ),
                row(
                  w.settingsSectionVoice,
                  Icons.headphones,
                  AccountAction.voice,
                ),
                row(
                  w.settingsAccount,
                  Icons.person_outline,
                  AccountAction.account,
                ),
                row(
                  w.settingsTitle,
                  Icons.settings_outlined,
                  AccountAction.settings,
                ),
              ] else ...[
                if (!tv)
                  row(
                    w.notesRecentTitle,
                    Icons.edit_note_outlined,
                    AccountAction.notes,
                    first: true,
                  ),
                row(
                  w.appTabInbox,
                  Icons.inbox_outlined,
                  AccountAction.inbox,
                  first: tv,
                ),
                row(
                  w.clientReadingActivity,
                  Icons.insights,
                  AccountAction.activity,
                ),
                row(
                  w.settingsTitle,
                  Icons.settings_outlined,
                  AccountAction.settings,
                ),
                row(
                  tv ? w.clientDisconnectTV : w.settingsSignOut,
                  Icons.logout,
                  AccountAction.exit,
                ),
              ],
            ],
          ),
        ),
      ),
    );
  }
}
