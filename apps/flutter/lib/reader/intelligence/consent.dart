import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import 'package:flutter/material.dart';
import '../../data/spending.dart';
import '../components.dart';
import 'sign_in.dart';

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
  } catch (_) {
    /* The settings row keeps a retry available. */
  }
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
          return ListTile(
            title: Text(context.words.settingsSendingText),
            subtitle: Text(
              terms?.summary ??
                  (s.hasError ? 'Couldn’t check. Try again.' : 'Checking…'),
            ),
            trailing: WpGlyph(s.hasError ? Icons.refresh : Icons.chevron_right),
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
  String? notice;
  SpendBounds get selected => SpendBounds(request, day);
  Future<void> save({bool withdraw = false}) async {
    if (saving || stale || (!withdraw && !t.changed(selected))) return;
    setState(() {
      saving = true;
      notice = null;
    });
    try {
      if (withdraw) {
        await widget.store.withdraw(t);
      } else {
        await widget.store.allow(t, selected);
      }
      if (mounted && ModalRoute.isCurrentOf(context) == true) {
        Navigator.pop(context);
      }
    } catch (e) {
      if (mounted) {
        setState(() {
          saving = false;
          stale = true;
          notice = '${humanError(e)} Reopen to check your latest limits.';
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
              label: Text(spendText(n, t.currency)),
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
            t.given ? '${t.label} spending' : 'Use your ${t.label} key?',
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
          'Only the passages you ask about leave, for ${t.recipients.join(', ')}. ${t.handling}',
        ),
        title(context.words.optionsConsentPay),
        Text(t.cost),
        if (t.metered) ...[
          bound('Most per request', t.bounds.requests, request, (n) {
            request = n;
            if (day < n) day = t.bounds.days.firstWhere((v) => v >= n);
          }),
          bound('Most per day', t.bounds.days, day, (n) {
            day = n;
            if (request > n) {
              request = t.bounds.requests.lastWhere((v) => v <= n);
            }
          }),
          Text(context.words.optionsConsentReserve),
        ] else ...[
          title(context.words.optionsConsentLimitTitle),
          Text(
            '$company doesn’t report a cost for each request. Set a spending limit on your $company account’s limits page.',
          ),
          if (t.limits?.isAbsolute == true)
            OutlinedButton(
              onPressed: () => openProvider(context, t.limits!),
              child: Text(context.words.optionsConsentOpenLimits),
            ),
        ],
        if (notice != null) Semantics(liveRegion: true, child: Text(notice!)),
        if (!t.given || t.metered)
          FilledButton(
            onPressed: saving || stale || !t.changed(selected)
                ? null
                : () => save(),
            child: Text(
              t.given ? context.words.optionsConsentSave : 'Allow $company',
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
            child: Text('Stop using $company'),
          ),
        TextButton(
          onPressed: () => openProvider(context, t.keys),
          child: Text(context.words.optionsManageKeys),
        ),
        Text(
          'Stopping here, or removing the key from WordPerch, doesn’t disable it at $company. Disable or delete it on $company’s keys page.',
        ),
      ],
    );
  }
}
