import 'package:flutter/material.dart';

import '../../data/catalog.dart';
import '../../domain/personalization.dart';
import '../../kit.dart';
import '../../ui/glass_menu.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../destinations.dart';
import '../device_style.dart';
import '../i18n/language.dart';
import '../inbox.dart';
import '../library_session.dart';
import '../navigation_ask.dart';
import '../primary_bar.dart';
import '../shelves.dart';
import 'account_action.dart';
import 'phone_account.dart';

export 'account_action.dart';

Future<AccountAction?> chooseAccountAction(
  BuildContext context,
  String name, {
  required bool tv,
}) {
  final d = displayOf(context);
  final phone = d.mobile && !tv;
  final duration = motion(context, phone ? 340 : 240);
  return showGeneralDialog<AccountAction>(
    context: context,
    barrierDismissible: true,
    barrierColor: phone && !AccessScope.opaque(context)
        ? Colors.black26
        : Colors.black38,
    barrierLabel: context.words.commonClose,
    transitionDuration: duration,
    transitionBuilder: (c, animation, _, child) {
      if (phone) return child;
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
            end: tv
                ? 58
                : phone
                ? 20
                : 16,
            start: 16,
            top: phone
                ? 60
                : tv
                ? 100
                : 64,
            bottom: 14,
          ),
          child: Material(
            type: MaterialType.transparency,
            child: phone
                ? GlassMenuReveal(
                    animation,
                    originY: -42,
                    child: SizedBox(
                      width: MediaQuery.textScalerOf(c).scale(16) > 20
                          ? 334
                          : 256,
                      child: PhoneAccountMenu(name),
                    ),
                  )
                : SizedBox(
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
                child: text(label, tv ? 27 : 18, lines: 3, tracking: -.3),
              ),
              if (value != AccountAction.settings || quick)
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
          if (value == AccountAction.settings && !quick)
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

class SettingsHeader extends StatelessWidget {
  const SettingsHeader({
    super.key,
    required this.session,
    required this.select,
    required this.open,
    required this.homeTab,
    required this.notebookTab,
    required this.askFromBar,
    required this.profile,
  });
  final LibrarySession session;
  final ValueChanged<Destination> select;
  final BookAction open;
  final FocusNode homeTab, notebookTab;
  final void Function(CatalogBook?, String?) askFromBar;
  final VoidCallback profile;
  @override
  Widget build(BuildContext context) {
    final prefs =
        StyleScope.of(context)?.settings.chrome ?? Personalization.defaults;
    final chats = session.reader.canAsk;
    void leave() => Navigator.of(context).popUntil((route) => route.isFirst);
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 24),
      child: Row(
        children: [
          if (MediaQuery.sizeOf(context).width >= 860)
            const SizedBox(width: 96),
          Expanded(
            child: Center(
              child: PrimaryBar(
                prefs: prefs,
                selected: null,
                select: (next) {
                  leave();
                  select(next);
                },
                homeTab: homeTab,
                notebookTab: notebookTab,
                chats: chats,
                ask: chats && prefs.enabled('ask')
                    ? NavigationAsk((book, spoken) {
                        leave();
                        askFromBar(book, spoken);
                      })
                    : null,
              ),
            ),
          ),
          circle(
            context.words.appTabInbox,
            Icons.notifications_none_rounded,
            () => showPage<void>(
              context,
              Inbox(session, open),
              location: const ReaderLocation(['inbox'], 'Inbox'),
            ),
          ),
          const SizedBox(width: 8),
          AccountBadge(session.reader.name, profile),
        ],
      ),
    );
  }
}
