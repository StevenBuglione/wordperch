import 'activity_page.dart';
import 'account_preferences.dart';
import 'inbox.dart';
import 'linked_libraries.dart';
import 'dart:async';
import 'pairing.dart';
import 'package:flutter/material.dart';
import '../data/access.dart';
import '../data/catalog.dart';
import '../kit.dart';
import 'ask.dart';
import 'components.dart';
import 'details.dart';
import 'library_grid.dart';
import 'library_session.dart';
import 'notebook.dart';
import 'owner_page.dart';
import 'reading_page.dart';
import 'shelves.dart';

enum Destination {
  home('Home', Icons.home_rounded),
  library('Library', Icons.auto_stories_outlined),
  ask('Ask', Icons.forum_outlined),
  notebook('Notebook', Icons.edit_note_rounded);

  const Destination(this.label, this.icon);
  final String label;
  final IconData icon;
}

class Workspace extends StatefulWidget {
  const Workspace(
    this.access,
    this.reader,
    this.exit, {
    super.key,
    this.takePair,
  });
  final Access access;
  final ReaderIdentity reader;
  final VoidCallback exit;
  final String? Function()? takePair;
  @override
  State<Workspace> createState() => _Workspace();
}

class _Workspace extends State<Workspace> {
  late final session = LibrarySession(widget.access, widget.reader);
  Timer? watcher;
  @override
  void initState() {
    super.initState();
    if (widget.takePair != null && !widget.access.api.isDisplay) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (!mounted) return;
        final code = widget.takePair!();
        if (code != null) {
          showPage<void>(context, DevicesPage(session.api, initialCode: code));
        }
      });
    }
    if (widget.access.api.isDisplay) {
      watcher = Timer.periodic(const Duration(minutes: 1), (_) async {
        try {
          final current = await widget.access.restore();
          if (mounted && current?.id != widget.reader.id) widget.exit();
        } catch (_) {
          /* A transient outage leaves the session intact. */
        }
      });
    }
  }

  final used = {Destination.home};
  var selected = Destination.home;
  @override
  void dispose() {
    watcher?.cancel();
    session.dispose();
    super.dispose();
  }

  void open(CatalogBook book) =>
      showPage<void>(context, BookDetails(session, book, open, read));
  Future<void> read(CatalogBook book, [String? href]) async {
    CatalogBook? current = book;
    while (mounted && current != null) {
      current = await showPage<CatalogBook>(
        context,
        ReadingPage(session, current, href),
      );
      href = null;
      if (mounted) session.refresh();
    }
  }

  void tab(Destination next) {
    if (selected == next) return;
    FocusManager.instance.primaryFocus?.unfocus();
    setState(() {
      selected = next;
      used.add(next);
    });
  }

  Future<void> profile() async {
    final item = await showPanel<String>(
      context,
      Builder(
        builder: (c) => Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            ListTile(
              leading: const Icon(Icons.person_outline),
              title: Text(widget.reader.name),
              subtitle: const Text('Reading account'),
            ),
            const Divider(),
            ListTile(
              leading: const Icon(Icons.inbox_outlined),
              title: const Text('Inbox'),
              onTap: () => Navigator.pop(c, 'inbox'),
            ),
            ListTile(
              leading: const Icon(Icons.insights),
              title: const Text('Reading activity'),
              onTap: () => Navigator.pop(c, 'activity'),
            ),
            ListTile(
              leading: const Icon(Icons.settings_outlined),
              title: const Text('Settings'),
              onTap: () => Navigator.pop(c, 'settings'),
            ),
            ListTile(
              leading: const Icon(Icons.logout),
              title: Text(
                widget.access.api.isDisplay ? 'Disconnect TV' : 'Sign out',
              ),
              onTap: () => Navigator.pop(c, 'exit'),
            ),
          ],
        ),
      ),
    );
    if (!mounted) return;
    if (item == 'inbox') {
      await showPage<void>(context, Inbox(session, open));
    } else if (item == 'activity') {
      await showPage<void>(context, ActivityPage(session, open));
    } else if (item == 'settings') {
      await showPage<void>(context, _Settings(session));
    }
    if (item == 'exit') {
      try {
        await session.api.signOut();
        if (mounted) widget.exit();
      } catch (e) {
        if (mounted) toast(context, humanError(e));
      }
    }
  }

  Widget page(Destination item) => switch (item) {
    Destination.home => DiscoveryView(session, open, read),
    Destination.library => LibraryGrid(session, open),
    Destination.ask => AskPage(session),
    Destination.notebook => NotebookPage(session),
  };
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final tabs = Destination.values
        .where((v) => v != Destination.ask || widget.reader.canAsk)
        .toList();
    final small = d.mobile || d.narrow;
    final nav = Row(
      mainAxisAlignment: MainAxisAlignment.spaceEvenly,
      children: [
        for (final item in tabs)
          Padding(
            padding: EdgeInsets.symmetric(horizontal: small ? 0 : 4),
            child: Press(
              item.label,
              () => tab(item),
              AnimatedContainer(
                duration: motion(context, 210),
                curve: curve,
                padding: EdgeInsets.symmetric(
                  horizontal: small
                      ? 17
                      : d.couch
                      ? 32
                      : 19,
                  vertical: d.couch ? 16 : 11,
                ),
                decoration: pane(
                  fill: item == selected
                      ? small
                            ? glass
                            : white
                      : Colors.transparent,
                ),
                child: small
                    ? Icon(item.icon, color: item == selected ? white : muted)
                    : text(
                        item.label,
                        d.couch ? 25 : 17,
                        bold: item == selected,
                        color: item == selected ? base : muted,
                      ),
              ),
              first: d.couch && item == selected,
            ),
          ),
        if (small)
          circle('Account', Icons.account_circle_outlined, profile, flat: true),
      ],
    );
    return PopScope(
      canPop: selected == Destination.home,
      onPopInvokedWithResult: (popped, _) {
        if (!popped) tab(Destination.home);
      },
      child: Column(
        children: [
          if (!small)
            SizedBox(
              height: d.couch ? 102 : 78,
              child: Stack(
                alignment: Alignment.center,
                children: [
                  Center(
                    child: Row(mainAxisSize: MainAxisSize.min, children: [nav]),
                  ),
                  Positioned(
                    right: d.inset,
                    child: circle(
                      'Account',
                      Icons.account_circle_outlined,
                      profile,
                      size: d.couch ? 60 : 46,
                    ),
                  ),
                ],
              ),
            ),
          Expanded(
            child: IndexedStack(
              index: tabs.indexOf(selected),
              children: [
                for (final item in tabs)
                  TickerMode(
                    enabled: item == selected,
                    child: used.contains(item)
                        ? page(item)
                        : const SizedBox.shrink(),
                  ),
              ],
            ),
          ),
          if (small && !d.short)
            Padding(
              padding: const EdgeInsets.symmetric(vertical: 6),
              child: nav,
            ),
          if (d.short)
            Center(
              child: ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 480),
                child: nav,
              ),
            ),
        ],
      ),
    );
  }
}

class _Settings extends StatelessWidget {
  const _Settings(this.session);
  final LibrarySession session;
  @override
  Widget build(BuildContext context) => Subpage(
    'Settings',
    Align(
      alignment: Alignment.topCenter,
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 680),
        child: ListView(
          padding: const EdgeInsets.all(18),
          children: [
            ListTile(
              leading: const Icon(Icons.person_outline),
              title: Text(session.reader.name),
              subtitle: const Text('Reading account'),
            ),
            FutureBuilder(
              future: session.admin,
              builder: (c, s) => s.data == true
                  ? ListTile(
                      leading: const Icon(Icons.admin_panel_settings_outlined),
                      title: const Text('Administration'),
                      onTap: () => showPage<void>(
                        c,
                        OwnerPage(session.access, reader: true),
                      ),
                    )
                  : const SizedBox.shrink(),
            ),
            ListTile(
              leading: const Icon(Icons.tune),
              title: const Text('Preferences'),
              subtitle: const Text('Library, updates and quiet hours'),
              onTap: () => showPage<void>(context, SyncedPreferences(session)),
            ),
            ListTile(
              leading: const Icon(Icons.privacy_tip_outlined),
              title: const Text('Your data'),
              onTap: () => showPage<void>(context, YourData(session.account)),
            ),
            if (!session.api.isDisplay)
              ListTile(
                leading: const Icon(Icons.library_books_outlined),
                title: const Text('Your libraries'),
                onTap: () => showPage<void>(context, LibraryAccounts(session)),
              ),
            ListTile(
              leading: const Icon(Icons.mail_outline),
              title: const Text('Contact administrator'),
              onTap: () =>
                  showPage<void>(context, FeedbackPage(session.account)),
            ),
            if (!session.api.isDisplay)
              ListTile(
                leading: const Icon(Icons.tv),
                title: const Text('Devices'),
                onTap: () => showPage<void>(context, DevicesPage(session.api)),
              ),
            ListTile(
              leading: const Icon(Icons.devices_outlined),
              title: const Text('Server'),
              subtitle: Text(session.api.server.host),
            ),
            ListTile(
              leading: const Icon(Icons.article_outlined),
              title: const Text('Open source licenses'),
              onTap: () => showLicensePage(
                context: context,
                applicationName: 'WordPerch',
              ),
            ),
          ],
        ),
      ),
    ),
  );
}
