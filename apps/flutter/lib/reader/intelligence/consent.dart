import 'package:material_ui/material_ui.dart';

import '../../data/spending.dart';
import '../../ui/leave_page.dart';
import '../../ui/whole_label.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../settings/item.dart';
import 'sign_in.dart';
import 'usage_words.dart';

Future<void> promptForKey(
  BuildContext context,
  Spending spending,
  String id,
) async {
  if (spending.api.isDisplay || displayOf(context).couch) return;
  try {
    final terms = await spending.read(id);
    if (context.mounted &&
        ModalRoute.isCurrentOf(context) == true &&
        !terms.given) {
      await showPanel<void>(context, ConsentPanel(spending, terms));
    }
  } on Object catch (_) {}
}

class ConsentRow extends StatefulWidget {
  const ConsentRow(this.store, this.id, {super.key});
  final Spending store;
  final String id;
  @override
  State<ConsentRow> createState() => _ConsentRowState();
}

class _ConsentRowState extends State<ConsentRow> {
  late Future<ProviderTerms> request = widget.store.read(widget.id);
  void reload() {
    if (mounted) setState(() => request = widget.store.read(widget.id));
  }

  @override
  Widget build(BuildContext context) {
    if (widget.store.api.isDisplay || displayOf(context).couch) {
      return const SizedBox.shrink();
    }
    return Semantics(
      container: true,
      child: FutureBuilder(
        future: request,
        builder: (c, s) {
          final terms = s.connectionState == ConnectionState.done
              ? s.data
              : null;
          return SettingsItem(
            context.words.settingsSendingText,
            detail: terms != null
                ? consentSummary(context.words, terms)
                : s.hasError
                ? context.words.aiConsentUnchecked
                : context.words.settingsChecking,
            disclose: true,
            onTap: terms == null
                ? (s.hasError ? reload : null)
                : () async {
                    await showPanel<void>(
                      context,
                      ConsentPanel(widget.store, terms),
                    );
                    reload();
                  },
          );
        },
      ),
    );
  }
}

class ConsentPanel extends StatefulWidget {
  const ConsentPanel(this.store, this.terms, {super.key});
  final Spending store;
  final ProviderTerms terms;
  @override
  State<ConsentPanel> createState() => _ConsentPanelState();
}

class _ConsentPanelState extends State<ConsentPanel> {
  late final t = widget.terms;
  late int request = t.bounds.request, day = t.bounds.day;
  bool saving = false, stale = false;
  Retold? noticeSaid;
  String? get notice => noticeSaid?.call(shownWords);
  SpendBounds get selected => SpendBounds(request, day);
  Future<void> save({bool withdraw = false}) async {
    if (saving || stale || (!withdraw && !t.changed(selected))) return;
    setState(() {
      saving = true;
      noticeSaid = null;
    });
    try {
      await holdPage(
        context,
        () => withdraw
            ? widget.store.withdraw(t)
            : widget.store.allow(t, selected),
      );
      if (mounted) {
        leavePage(context);
      }
    } on Object catch (e) {
      if (mounted) {
        setState(() {
          saving = false;
          stale = true;
          noticeSaid = (w) => w.aiConsentReopen(humanError(e));
        });
      }
    }
  }

  Widget title(String name) => Semantics(
    header: true,
    child: Text(name, style: Theme.of(context).textTheme.titleMedium),
  );
  Widget bound(
    String name,
    List<int> values,
    int current,
    ValueChanged<int> choose,
  ) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      title(name),
      Wrap(
        spacing: 8,
        children: [
          for (final n in values)
            ChoiceChip(
              showCheckmark: false,
              label: FitLine(Text(spendText(n, t.currency))),
              selected: current == n,
              onSelected: saving || stale
                  ? null
                  : (_) => setState(() => choose(n)),
            ),
        ],
      ),
    ],
  );
  @override
  Widget build(BuildContext context) {
    if (widget.store.api.isDisplay || displayOf(context).couch) {
      return const SizedBox.shrink();
    }
    final company = t.company;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: 12,
      children: [
        Semantics(
          header: true,
          child: Text(
            t.given
                ? context.words.optionsConsentSpending(t.label)
                : context.words.optionsConsentTitle(t.label),
            style: Theme.of(context).textTheme.titleLarge,
          ),
        ),
        Text(
          !t.given
              ? context.words.optionsConsentNew
              : t.metered
              ? context.words.optionsConsentMetered
              : context.words.optionsConsentGiven,
        ),
        title(context.words.optionsConsentLeavesTitle),
        Text(
          context.words.optionsConsentLeaves(
            t.recipients.join(', '),
            t.handling,
          ),
        ),
        title(context.words.optionsConsentPay),
        Text(t.cost),
        if (t.metered) ...[
          bound(
            context.words.optionsConsentPerRequest,
            t.bounds.requests,
            request,
            (n) {
              request = n;
              if (day < n) day = t.bounds.days.firstWhere((v) => v >= n);
            },
          ),
          bound(context.words.optionsConsentPerDay, t.bounds.days, day, (n) {
            day = n;
            if (request > n) {
              request = t.bounds.requests.lastWhere((v) => v <= n);
            }
          }),
          Text(context.words.optionsConsentReserve),
        ] else ...[
          title(context.words.optionsConsentLimitTitle),
          Text(context.words.optionsConsentNoCost(company)),
          if (t.limits?.isAbsolute == true)
            OutlinedButton(
              onPressed: () => openProvider(context, t.limits!),
              child: Text(context.words.optionsConsentOpenLimits),
            ),
        ],
        if (notice != null) Semantics(liveRegion: true, child: Text(notice!)),
        if (!t.given || t.metered)
          FilledButton(
            onPressed: saving || stale || !t.changed(selected) ? null : save,
            child: Text(
              t.given
                  ? context.words.optionsConsentSave
                  : context.words.optionsConsentAllow(company),
            ),
          ),
        if (!t.given || stale)
          OutlinedButton(
            onPressed: saving ? null : () => Navigator.pop(context),
            child: Text(
              stale
                  ? context.words.commonClose
                  : context.words.optionsConsentNotNow,
            ),
          )
        else
          OutlinedButton(
            onPressed: saving ? null : () => save(withdraw: true),
            child: Text(context.words.optionsConsentStop(company)),
          ),
        TextButton(
          onPressed: () => openProvider(context, t.keys),
          child: Text(context.words.optionsManageKeys),
        ),
        Text(context.words.optionsConsentDisable(company)),
      ],
    );
  }
}
