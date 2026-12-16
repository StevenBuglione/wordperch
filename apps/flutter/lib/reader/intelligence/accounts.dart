import 'package:flutter/material.dart';
import '../../data/ai_accounts.dart';
import '../../data/free_models.dart';
import '../../kit.dart';
import '../chat/terms.dart';
import '../components.dart';
import '../library_session.dart';
import '../panel_row.dart';
import 'sign_in.dart';

class IntelligenceAccounts extends StatefulWidget {
  const IntelligenceAccounts(
    this.session, {
    this.fromChat = false,
    this.link,
    super.key,
  });
  final LibrarySession session;
  final bool fromChat;
  final SignInLink? link;
  @override
  State<IntelligenceAccounts> createState() => _IntelligenceAccountsState();
}

class _IntelligenceAccountsState extends State<IntelligenceAccounts> {
  late final remote = AiAccounts(widget.session.api, widget.session.reader.id);
  late Future<AccountList> request = remote.list();
  @override
  void initState() {
    super.initState();
    if (widget.link != null) {
      WidgetsBinding.instance.addPostFrameCallback(
        (_) => receive(widget.link!),
      );
    }
  }

  Future<void> receive(SignInLink link) async {
    try {
      final list = await request;
      if (!mounted || ModalRoute.isCurrentOf(context) != true) return;
      final account = list.find(link.provider);
      if (account == null ||
          !account.canStart ||
          account.linked ||
          !list.personal) {
        toast(context, account?.status ?? 'This account isn’t available.');
        return;
      }
      await open(list, account, link: link);
    } catch (_) {
      /* Leave the current account list's retry available. */
    }
  }

  void reload() {
    if (mounted) setState(() => request = remote.list());
  }

  Future<void> open(
    AccountList list,
    AiAccount account, {
    SignInLink? link,
  }) async {
    final s = widget.session;
    if (widget.fromChat || link != null) {
      if (!list.personal || !account.canStart) return;
      final connected = await connectAccount(
        context,
        remote,
        account,
        s.reader.name,
        reference: link?.reference,
      );
      if (!mounted) return;
      if (connected && widget.fromChat) {
        Navigator.pop(context);
        return;
      }
    } else {
      await showPage<void>(
        context,
        AccountDetail(remote, account.id, s.reader.name, list),
      );
    }
    reload();
  }

  @override
  Widget build(BuildContext context) {
    final chat = widget.fromChat, tv = displayOf(context).couch;
    final title = chat ? 'Connect an account' : 'Intelligence';
    final body = Pending(request, (list) {
      final accounts = chat ? chatAccounts(list.all).toList() : list.all;
      if (accounts.isEmpty) {
        return Notice(
          chat
              ? 'Your server’s owner hasn’t turned on Claude, ChatGPT or OpenRouter.'
              : 'Your server hasn’t made any AI accounts available.',
        );
      }
      return ListView(
        padding: EdgeInsets.symmetric(horizontal: tv ? 40 : 18, vertical: 16),
        children: [
          if (!chat)
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
              child: Semantics(
                header: true,
                child: text('Accounts', tv ? 26 : 17, color: muted, bold: true),
              ),
            ),
          for (final account in accounts)
            AccountRow(
              account,
              chat: chat,
              freeOnly: list.freeOnly,
              open:
                  account.available &&
                      (!chat ||
                          account.canStart && !account.linked && list.personal)
                  ? () => open(list, account)
                  : null,
            ),
        ],
      );
    }, retry: reload);
    if (chat) {
      return Column(
        children: [
          Row(
            children: [
              Expanded(
                child: Semantics(
                  header: true,
                  child: text(title, 21, bold: true),
                ),
              ),
              IconButton(
                tooltip: 'Close',
                icon: const Icon(Icons.close),
                onPressed: () => Navigator.pop(context),
              ),
            ],
          ),
          Expanded(child: body),
        ],
      );
    }
    return Subpage(
      title,
      Align(
        alignment: Alignment.topCenter,
        child: ConstrainedBox(
          constraints: BoxConstraints(maxWidth: tv ? 1220 : 720),
          child: body,
        ),
      ),
    );
  }
}

class AccountRow extends StatelessWidget {
  const AccountRow(
    this.account, {
    required this.chat,
    required this.freeOnly,
    this.open,
    super.key,
  });
  final AiAccount account;
  final bool chat;
  final bool? freeOnly;
  final VoidCallback? open;
  @override
  Widget build(BuildContext context) {
    final a = account;
    final tv = displayOf(context).couch;
    final cost = a.chatCost(freeOnly), handling = a.chatPrivacy(freeOnly);
    return PanelRow(
      ListTile(
        contentPadding: EdgeInsets.symmetric(
          horizontal: tv ? 20 : 8,
          vertical: tv ? 18 : 8,
        ),
        leading: CircleAvatar(
          radius: tv ? 28 : 20,
          child: ExcludeSemantics(
            child: text(a.badge, tv ? 20 : 14, bold: true, color: base),
          ),
        ),
        title: text(
          [a.label, if (!chat && a.harness != null) a.harness!].join(' · '),
          tv ? 26 : 17,
          bold: true,
        ),
        subtitle: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: 5,
          children: [
            text(a.status, tv ? 21 : 14, color: muted),
            if (chat && cost != null) text(cost, 14, color: muted),
            if (chat && handling != null) text(handling, 14, color: muted),
            if (chat && open != null) text(a.action, 15, bold: true),
          ],
        ),
        trailing: open == null ? null : const Icon(Icons.chevron_right),
        onTap: open,
      ),
    );
  }
}

class AccountDetail extends StatefulWidget {
  const AccountDetail(
    this.remote,
    this.id,
    this.reader,
    this.initial, {
    super.key,
  });
  final AiAccounts remote;
  final String id, reader;
  final AccountList initial;
  @override
  State<AccountDetail> createState() => _AccountDetailState();
}

class _AccountDetailState extends State<AccountDetail> {
  late AccountList list = widget.initial;
  bool busy = false;
  String? notice;
  Future<void> refresh() async {
    final latest = await widget.remote.list();
    if (mounted) setState(() => list = latest);
  }

  Future<void> change(
    AiAccount a, {
    bool remove = false,
    bool qr = false,
  }) async {
    if (busy || !mounted || (!list.personal && !qr)) return;
    setState(() {
      busy = true;
      notice = null;
    });
    try {
      if (remove) {
        final confirmed = await showDialog<bool>(
          context: context,
          builder: (c) => AlertDialog(
            title: Text('${a.disconnect} · ${a.label}?'),
            content: Text(
              a.key
                  ? 'Remove the key from WordPerch on all your devices? To disable it at the provider, visit ${a.domain}.'
                  : 'Disconnect this account from WordPerch on all your devices? You can check access at ${a.domain}.',
            ),
            actions: [
              TextButton(
                onPressed: () => Navigator.pop(c, false),
                child: const Text('Cancel'),
              ),
              FilledButton(
                onPressed: () => Navigator.pop(c, true),
                child: Text(a.disconnect),
              ),
            ],
          ),
        );
        if (!mounted || confirmed != true) return;
        if (!await widget.remote.disconnect(a)) {
          notice = 'Couldn’t confirm removal. Check access at ${a.domain}.';
        }
      } else {
        final ok = await connectAccount(
          context,
          widget.remote,
          a,
          widget.reader,
          qrOnly: qr,
        );
        if (!mounted || !ok) return;
        if (a.id == 'openrouter' && list.personal) {
          await reviewTerms(
            context,
            FreeModels(widget.remote.api, widget.remote.reader),
          );
        }
      }
      if (mounted) await refresh();
    } catch (e) {
      notice = humanError(e);
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final a = list.find(widget.id);
    if (a == null) {
      return const Subpage(
        'Account',
        Notice('This account is no longer offered.'),
      );
    }
    final tv = displayOf(context).couch || !list.personal;
    return Subpage(
      a.label,
      Align(
        alignment: Alignment.topCenter,
        child: ConstrainedBox(
          constraints: BoxConstraints(maxWidth: tv ? 1100 : 680),
          child: ListView(
            padding: const EdgeInsets.all(18),
            children: [
              PanelRow(
                ListTile(
                  title: const Text('Account'),
                  subtitle: Text(a.status),
                ),
              ),
              if (busy) const LinearProgressIndicator(),
              if (notice != null)
                Semantics(
                  liveRegion: true,
                  child: text(notice!, 16, color: gold),
                ),
              if (a.available && !tv) ...[
                if (a.canStart || a.key)
                  ListTile(
                    title: Text(a.key && a.linked ? 'Replace key' : a.action),
                    subtitle: Text(a.domain),
                    onTap: busy ? null : () => change(a),
                  ),
                if (a.linked || a.key && a.state == 'needs_sign_in')
                  ListTile(
                    title: Text(a.disconnect),
                    subtitle: const Text('On all your devices'),
                    onTap: busy ? null : () => change(a, remove: true),
                  ),
              ],
              if (a.canStart && !a.key)
                PanelRow(
                  ListTile(
                    title: const Text('Scan to sign in'),
                    leading: const Icon(Icons.qr_code),
                    onTap: busy ? null : () => change(a, qr: true),
                  ),
                ),
              if (!tv && a.available)
                ListTile(
                  title: Text('Open ${a.label}'),
                  subtitle: Text(a.domain),
                  trailing: const Icon(Icons.open_in_new),
                  onTap: () => openProvider(context, Uri.https(a.domain)),
                ),
              if (a.cost != null)
                PanelRow(
                  ListTile(
                    title: const Text('Who pays'),
                    subtitle: Text(a.cost!),
                  ),
                ),
              if (a.privacy != null)
                PanelRow(
                  ListTile(
                    title: const Text('What it receives'),
                    subtitle: Text(a.privacy!),
                  ),
                ),
            ],
          ),
        ),
      ),
    );
  }
}
