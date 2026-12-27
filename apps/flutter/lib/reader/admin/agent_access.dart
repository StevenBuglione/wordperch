import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/agent_access.dart';
import '../../data/agent_link.dart';
import '../../data/api/models.g.dart' show AgentRequest;
import '../../ui/leave_page.dart';
import '../../ui/whole_label.dart';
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
  late final work = AgentReview(widget.api);
  final field = TextEditingController();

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
    work.dispose();
    field.dispose();
    super.dispose();
  }

  Future<void> review() async {
    final code = agentCodeFrom(field.text);
    if (work.busy || code == null) return;
    await work.review(code, (agent) => decide(agent, code));
    if (work.failure case final failure? when mounted) {
      toast(context, _said(context, failure));
    }
  }

  Future<void> decide(AgentRequest agent, String code) async {
    if (!mounted) return;
    final decided = await Navigator.of(context).push<bool>(
      SettingsDetail<bool>(
        title: context.words.agentAccessTitle,
        sheet: false,
        reduced: MediaQuery.disableAnimationsOf(context),
        builder: (_) =>
            PhoneOwnerStyle(child: AgentApprovalPage(widget.api, agent, code)),
      ),
    );
    if (decided == null || !mounted) return;
    field.clear();
    if (decided) {
      toast(context, context.words.agentAccessAllowed(agent.name_));
    }
    widget.approved();
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: work,
    builder: (context, _) => _form(context),
  );

  InputDecoration _labelled(String words) {
    final (plain, whole) = WholeLabel.of(context, words);
    return InputDecoration(labelText: plain, label: whole);
  }

  Widget _form(BuildContext context) => panel([
    text(context.words.agentAccessTitle, 17, bold: true),
    Text(context.words.agentAccessEnterCode),
    TextField(
      controller: field,
      enabled: !work.busy,
      autocorrect: false,
      enableSuggestions: false,
      textCapitalization: TextCapitalization.characters,
      textInputAction: TextInputAction.go,
      decoration: _labelled(context.words.agentAccessCode),
      onSubmitted: (_) => review(),
    ),
    gap(12),
    ValueListenableBuilder(
      valueListenable: field,
      builder: (context, value, _) => FilledButton(
        onPressed: work.busy || agentCodeFrom(value.text) == null
            ? null
            : review,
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
  late final work = AgentDecision(widget.api, widget.agent, widget.code);

  @override
  void dispose() {
    work.dispose();
    super.dispose();
  }

  Future<void> decide({required bool allow}) async {
    if (work.busy || work.decided) return;
    final done = await holdPage(
      context,
      () => allow ? work.allow(days: days) : work.refuse(),
    );
    if (!mounted) return;
    if (done) return leavePage(context, allow);
    if (work.failure case final failure?) {
      toast(context, _said(context, failure));
    }
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: work,
    builder: (context, _) => _page(context),
  );

  Widget _page(BuildContext context) {
    final busy = work.busy || work.decided;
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
