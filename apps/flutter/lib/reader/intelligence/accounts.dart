import 'package:material_ui/material_ui.dart';

import '../../data/ai_accounts.dart';
import '../../data/reading_models.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../connections/credentials.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../market/ai_to_add.dart';
import '../panel_row.dart';
import '../settings/heading.dart';
import '../settings/pane.dart';
import '../settings/phone_rows.dart';
import 'account_detail.dart';
import 'account_words.dart';
import 'device_accounts.dart';
import 'model_controls.dart';
import 'provider_tile.dart';
import 'sign_in.dart';

class AccountPreview extends InheritedWidget {
  const AccountPreview({
    required this.buildPanel,
    required super.child,
    super.key,
  });
  final Widget Function(LibrarySession) buildPanel;
  @override
  bool updateShouldNotify(AccountPreview oldWidget) =>
      buildPanel != oldWidget.buildPanel;
}

class IntelligenceAccounts extends StatefulWidget {
  const IntelligenceAccounts(
    this.session, {
    this.fromChat = false,
    this.embedded = false,
    this.reason,
    this.link,
    super.key,
  });
  final LibrarySession session;
  final bool fromChat, embedded;
  final String? reason;
  final SignInLink? link;
  @override
  State<IntelligenceAccounts> createState() => _IntelligenceAccountsState();
}

class _IntelligenceAccountsState extends State<IntelligenceAccounts> {
  late final remote = AiAccounts(widget.session.api, widget.session.reader.id);
  late Future<AccountList> request = remote.list(withVault: !widget.fromChat);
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
        toast(
          context,
          account?.status(context.words) ?? context.words.aiAccountGone,
        );
        return;
      }
      await open(list, account, link: link);
    } on Object catch (_) {}
  }

  void reload() {
    if (mounted) {
      setState(() => request = remote.list(withVault: !widget.fromChat));
    }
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
      await openPreference<void>(
        context,
        AccountDetail(remote, account.id, s.reader.name, list),
      );
    }
    reload();
  }

  @override
  Widget build(BuildContext context) {
    final chat = widget.fromChat, tv = displayOf(context).couch;
    if (!chat && !tv && !widget.session.api.isDisplay && widget.link == null) {
      final preview = context
          .dependOnInheritedWidgetOfExactType<AccountPreview>();
      if (preview != null) return preview.buildPanel(widget.session);
    }
    final title = chat
        ? 'Connect an account'
        : displayOf(context).mobile
        ? context.words.phoneAiAccounts
        : 'Intelligence';
    Widget body(BuildContext context) => Pending(request, (list) {
      final accounts = chat ? chatAccounts(list.all).toList() : list.all;
      final mobile = displayOf(context).mobile;
      final offers = mobile && !widget.session.api.isDisplay
          ? AiToAdd(
              widget.session.api,
              alone: accounts.isEmpty,
              added: ({required connected}) {
                if (chat && connected) {
                  Navigator.pop(context);
                } else {
                  reload();
                }
              },
            )
          : null;
      if (accounts.isEmpty && chat && offers == null) {
        return Notice(
          [?widget.reason, context.words.aiConnectNone].join('\n\n'),
        );
      }
      final phone = !chat && displayOf(context).mobile;
      final local = remote.api.personal;
      final served = {
        for (final a in list.all) a.id,
        for (final a in list.retired) a.provider,
      };
      final entries = [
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
      ];
      final models = ModelControls(
        ReadingModels(remote.api, remote.reader),
        overview: !phone,
        key: ObjectKey(list),
      );
      return ListView(
        padding: flowInsets(
          context,
          EdgeInsets.symmetric(
            horizontal: tv
                ? 40
                : displayOf(context).mobile
                ? 16
                : 18,
            vertical: 16,
          ),
        ),
        children: [
          if (widget.reason case final reason?)
            Padding(
              padding: const EdgeInsets.fromLTRB(12, 0, 12, 18),
              child: text(
                reason,
                16,
                color: muted,
                height: 1.4,
                phone: PhoneText.second,
              ),
            ),
          if (!chat && !phone) models,
          if (!chat &&
              (!phone || entries.isEmpty) &&
              (accounts.isNotEmpty || list.retired.isNotEmpty))
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
              child: Semantics(
                header: true,
                child: text(
                  context.words.clientAccounts,
                  tv ? 26 : 17,
                  color: muted,
                  bold: true,
                ),
              ),
            ),
          if (chat && mobile && entries.isNotEmpty)
            PhoneGroup(entries, indent: 70)
          else if (phone && entries.isNotEmpty)
            PhoneGroup(entries, title: context.words.clientAccounts, indent: 64)
          else
            ...entries,
          ?offers,
          if (!chat)
            for (final secret in list.retired)
              VaultRow(widget.session, secret, reload, manage: list.personal),
          if (phone) models,
          if (!chat && !tv && local != null)
            for (final provider in local.supported)
              if (!served.contains(provider.name))
                DeviceAccountRow(
                  local,
                  remote.reader,
                  provider,
                  key: ValueKey((local, remote.reader, provider)),
                ),
        ],
      );
    }, retry: reload);
    if (chat && widget.embedded) return body(context);
    if (chat) {
      return Column(
        children: [
          Row(
            children: [
              Expanded(
                child: Semantics(
                  header: true,
                  child: text(title, 21, bold: true, phone: PhoneText.lead),
                ),
              ),
              IconButton(
                tooltip: context.words.commonClose,
                icon: const WpGlyph(Icons.close),
                onPressed: () => Navigator.pop(context),
              ),
            ],
          ),
          Expanded(child: body(context)),
        ],
      );
    }
    return PreferencePage.flowing(
      title,
      (context) => Align(
        alignment: Alignment.topCenter,
        child: ConstrainedBox(
          constraints: BoxConstraints(
            maxWidth: tv ? 1220 : settingsColumn(context, 720),
          ),
          child: body(context),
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
  Widget _choice(BuildContext context, AiAccount a) {
    final connects = open != null;
    return PhoneRow(
      a.label,
      leading: ProviderTile(a, side: 36),
      subtitle: [
        a.chatCost(freeOnly),
        a.chatPrivacy(freeOnly),
      ].nonNulls.join('\n'),
      disclosure: false,
      onTap: open,
      trailing: text(
        connects
            ? context.words.optionsAiConnectButton
            : a.status(context.words),
        16,
        weight: connects ? FontWeight.w600 : null,
        color: connects ? gold : muted,
        phone: PhoneText.body,
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final a = account;
    final tv = displayOf(context).couch;
    final cost = a.chatCost(freeOnly), handling = a.chatPrivacy(freeOnly);
    if (displayOf(context).mobile) {
      if (chat) return _choice(context, a);
      return PhoneRow(
        a.label,
        leading: ProviderTile(a),
        value: a.status(context.words),
        onTap: open,
      );
    }
    return PanelRow(
      ListTile(
        contentPadding: EdgeInsets.symmetric(
          horizontal: tv ? 20 : 8,
          vertical: tv ? 18 : 8,
        ),
        leading: ProviderTile(a, side: tv ? 56 : 40),
        title: text(a.label, tv ? 26 : 17, bold: true),
        subtitle: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: 5,
          children: [
            text(
              a.status(context.words),
              tv ? 21 : 14,
              color: muted,
              phone: PhoneText.second,
            ),
            if (chat && cost != null)
              text(cost, 14, color: muted, phone: PhoneText.second),
            if (chat && handling != null)
              text(handling, 14, color: muted, phone: PhoneText.second),
            if (chat && open != null)
              text(a.action(context.words), 15, bold: true),
          ],
        ),
        trailing: open == null ? null : const WpGlyph(Icons.chevron_right),
        onTap: open,
      ),
    );
  }
}
