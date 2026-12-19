import 'package:flutter/material.dart';

import '../../data/catalog.dart';
import '../../domain/personalization.dart';
import '../../kit.dart';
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

enum AccountAction { inbox, activity, settings, exit }

Future<AccountAction?> chooseAccountAction(
  BuildContext context,
  String name, {
  required bool tv,
}) {
  return showPanel<AccountAction>(
    context,
    Builder(
      builder: (c) => Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          ListTile(
            leading: const WpGlyph(Icons.person_outline),
            title: Text(name),
            subtitle: Text(context.words.clientReadingAccount),
          ),
          const Divider(),
          ListTile(
            leading: const Icon(Icons.inbox_outlined),
            title: Text(context.words.appTabInbox),
            onTap: () => Navigator.pop(c, AccountAction.inbox),
          ),
          ListTile(
            leading: const Icon(Icons.insights),
            title: Text(context.words.clientReadingActivity),
            onTap: () => Navigator.pop(c, AccountAction.activity),
          ),
          ListTile(
            leading: const WpGlyph(Icons.settings_outlined),
            title: Text(context.words.settingsTitle),
            onTap: () => Navigator.pop(c, AccountAction.settings),
          ),
          ListTile(
            leading: const Icon(Icons.logout),
            title: Text(
              tv
                  ? context.words.clientDisconnectTV
                  : context.words.settingsSignOut,
            ),
            onTap: () => Navigator.pop(c, AccountAction.exit),
          ),
        ],
      ),
    ),
  );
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
