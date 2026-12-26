import 'package:material_ui/material_ui.dart';

import '../../data/discovery.dart';
import '../../data/tv_people.dart';
import '../../kit.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../session_host.dart';
import '../settings/account_action.dart';
import 'rows.dart';
import 'side.dart';
import 'xray.dart' show couchSidePadding;

Future<void> openCouchAccount(
  BuildContext context,
  LibrarySession session,
  ValueChanged<AccountAction> show,
) => showCouchSide<void>(context, _Account(session, show), width: 560);

class _Account extends StatefulWidget {
  const _Account(this.session, this.show);
  final LibrarySession session;
  final ValueChanged<AccountAction> show;

  @override
  State<_Account> createState() => _AccountState();
}

class _AccountState extends State<_Account> {
  late final Future<Discovery> _home = widget.session.home;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    CouchRow row(String title, IconData icon, AccountAction action) => CouchRow(
      title,
      () => widget.show(action),
      icon: icon,
      first: action == AccountAction.activity,
    );
    return ListView(
      padding: couchSidePadding(context),
      children: [
        Padding(
          padding: const EdgeInsets.fromLTRB(CouchRow.inset, 0, 0, 30),
          child: FutureBuilder(
            future: _home,
            builder: (context, home) => Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              spacing: 6,
              children: [
                text(words.couchReader, CouchText.small, color: muted),
                Semantics(
                  header: true,
                  child: text(
                    home.data?.readerName ?? '',
                    CouchText.head,
                    bold: true,
                    tracking: -.6,
                    lines: 2,
                  ),
                ),
              ],
            ),
          ),
        ),
        row(
          words.clientReadingActivity,
          Icons.insights,
          AccountAction.activity,
        ),
        row(
          words.couchNews,
          Icons.notifications_none_rounded,
          AccountAction.inbox,
        ),
        row(
          words.settingsTitle,
          Icons.settings_outlined,
          AccountAction.settings,
        ),
        row(
          switch (_shared(context)) {
            final person? => words.whoRemove(person.name),
            null => words.clientDisconnectTV,
          },
          Icons.logout,
          AccountAction.exit,
        ),
      ],
    );
  }
}

TvPerson? _shared(BuildContext context) =>
    switch (SessionHost.peopleOf(context)) {
      final people? when people.all.length > 1 => people.now,
      _ => null,
    };

Future<bool> askCouchDisconnect(BuildContext context) async {
  final person = _shared(context);
  return await showGeneralDialog<bool>(
        context: context,
        barrierColor: Tones.of(context).canvas.withValues(alpha: .9),
        transitionDuration: motion(context, 220),
        transitionBuilder: (_, shown, _, child) =>
            FadeTransition(opacity: shown, child: child),
        pageBuilder: (context, _, _) {
          final words = context.words;
          return Material(
            type: MaterialType.transparency,
            child: Center(
              child: SizedBox(
                width: 900,
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Semantics(
                      header: true,
                      child: text(
                        person == null
                            ? words.couchDisconnectAsk
                            : words.whoRemoveAsk(person.name),
                        CouchText.page,
                        bold: true,
                        tracking: -1.2,
                        align: TextAlign.center,
                      ),
                    ),
                    gap(20),
                    text(
                      person == null
                          ? words.couchDisconnectNote
                          : words.whoRemoveNote,
                      CouchText.body,
                      color: muted,
                      align: TextAlign.center,
                      height: 1.4,
                    ),
                    gap(48),
                    Row(
                      mainAxisAlignment: MainAxisAlignment.center,
                      spacing: 24,
                      children: [
                        action(
                          words.couchStay,
                          null,
                          () => Navigator.pop(context, false),
                          tv: true,
                          first: true,
                        ),
                        action(
                          person == null
                              ? words.couchDisconnect
                              : words.whoRemoveYes,
                          null,
                          () => Navigator.pop(context, true),
                          tv: true,
                        ),
                      ],
                    ),
                  ],
                ),
              ),
            ),
          );
        },
      ) ??
      false;
}
