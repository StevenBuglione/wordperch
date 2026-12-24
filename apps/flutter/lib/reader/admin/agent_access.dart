import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/agent_link.dart';
import '../../data/api/calls.g.dart';
import '../../data/api/models.g.dart'
    show AgentApproval, AgentCode, AgentRequest;
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../settings/heading.dart';
import '../settings/phone_choice.dart';
import '../settings/phone_rows.dart';
import '../settings/route.dart';
import 'common.dart';
import 'phone_style.dart';

class AgentEntry extends StatefulWidget {
  const AgentEntry(
    this.api, {
    this.takeCode,
    required this.approved,
    super.key,
  });
  final Api api;
  final String? Function()? takeCode;
  final VoidCallback approved;
  @override
  State<AgentEntry> createState() => _AgentEntry();
}

class _AgentEntry extends State<AgentEntry> {
  final field = TextEditingController();
  bool busy = false;

  @override
  void initState() {
    super.initState();
    final code = widget.takeCode?.call();
    if (code == null) return;
    field.text = code;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) unawaited(review());
    });
  }

  @override
  void dispose() {
    field.dispose();
    super.dispose();
  }

  Future<void> review() async {
    final code = agentCodeFrom(field.text);
    if (busy || code == null) return;
    setState(() => busy = true);
    try {
      final agent = await ApiCalls(
        widget.api,
      ).reviewAgentAccess(body: AgentCode(code: code));
      if (!mounted) return;
      final decided = await Navigator.of(context).push<bool>(
        SettingsDetail<bool>(
          title: context.words.agentAccessTitle,
          sheet: false,
          reduced: MediaQuery.disableAnimationsOf(context),
          builder: (_) => PhoneOwnerStyle(
            child: AgentApprovalPage(widget.api, agent, code),
          ),
        ),
      );
      if (decided == null || !mounted) return;
      field.clear();
      if (decided) {
        toast(context, context.words.agentAccessAllowed(agent.name_));
      }
      widget.approved();
    } on Object catch (e) {
      if (mounted) toast(context, _said(context, e));
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  @override
  Widget build(BuildContext context) => panel([
    text(context.words.agentAccessTitle, 17, bold: true),
    Text(context.words.agentAccessEnterCode),
    TextField(
      controller: field,
      enabled: !busy,
      autocorrect: false,
      enableSuggestions: false,
      textCapitalization: TextCapitalization.characters,
      textInputAction: TextInputAction.go,
      decoration: InputDecoration(labelText: context.words.agentAccessCode),
      onSubmitted: (_) => review(),
    ),
    gap(12),
    ValueListenableBuilder(
      valueListenable: field,
      builder: (context, value, _) => FilledButton(
        onPressed: busy || agentCodeFrom(value.text) == null ? null : review,
        child: Text(context.words.agentAccessContinue),
      ),
    ),
  ]);
}

String _said(BuildContext context, Object error) =>
    error is ApiFailure && error.status == 404
    ? context.words.agentAccessNoneWaiting
    : humanError(error);

class AgentApprovalPage extends StatefulWidget {
  const AgentApprovalPage(this.api, this.agent, this.code, {super.key});
  final Api api;
  final AgentRequest agent;
  final String code;
  @override
  State<AgentApprovalPage> createState() => _AgentApprovalPage();
}

class _AgentApprovalPage extends State<AgentApprovalPage> {
  int days = 30;
  bool busy = false;

  Future<void> decide({required bool allow}) async {
    if (busy) return;
    setState(() => busy = true);
    final calls = ApiCalls(widget.api);
    try {
      if (allow) {
        await calls.approveAgentAccess(
          id: widget.agent.id,
          body: AgentApproval(code: widget.code, expiresInDays: days),
        );
      } else {
        await calls.refuseAgentAccess(
          id: widget.agent.id,
          body: AgentCode(code: widget.code),
        );
      }
      if (mounted) Navigator.pop(context, allow);
    } on Object catch (e) {
      if (!mounted) return;
      toast(context, _said(context, e));
      setState(() => busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final tones = Tones.of(context);
    final ends = MaterialLocalizations.of(
      context,
    ).formatMediumDate(DateTime.now().add(Duration(days: days)));
    Widget line(String words, {required bool allowed}) => PhoneRow(
      words,
      leading: WpGlyph(
        allowed ? Icons.check : Icons.close,
        color: allowed ? tones.accent : tones.secondary,
      ),
    );
    return PhoneSettingsPage(w.agentAccessTitle, [
      PhoneGroup([
        PhoneRow(widget.agent.name_, emphasis: true),
      ], footer: w.agentAccessOnlyIfYours),
      PhoneGroup(
        [
          for (final words in [
            w.agentAccessCanServer,
            w.agentAccessCanLibraries,
            w.agentAccessCanPeople,
            w.agentAccessCanMessages,
          ])
            line(words, allowed: true),
        ],
        title: w.agentAccessCan,
        indent: 62,
      ),
      PhoneGroup(
        [
          for (final words in [
            w.agentAccessCannotRead,
            w.agentAccessCannotAdmins,
          ])
            line(words, allowed: false),
        ],
        title: w.agentAccessCannot,
        indent: 62,
      ),
      PhoneGroup([
        PhoneChoice(
          w.agentAccessFor,
          {
            7: w.agentAccess_7Days,
            30: w.adminKey_30Days,
            90: w.adminKey_90Days,
          },
          days,
          (next) => setState(() => days = next),
        ),
      ], footer: w.agentAccessEnds(ends)),
      PhoneGroup([
        PhoneRow(
          w.agentAccessAllow,
          disclosure: false,
          tint: busy ? tones.secondary : tones.accent,
          onTap: busy ? null : () => decide(allow: true),
        ),
        PhoneRow(
          w.agentAccessRefuse,
          disclosure: false,
          tint: busy ? tones.secondary : Theme.of(context).colorScheme.error,
          onTap: busy ? null : () => decide(allow: false),
        ),
      ]),
    ]);
  }
}
