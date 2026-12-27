import 'package:material_ui/material_ui.dart';

import '../../ui/leave_page.dart';
import '../../ui/whole_label.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../settings/heading.dart';
import '../settings/phone_choice.dart';
import 'common.dart';
import 'decision.dart';

const accessRights = ['download', 'upload', 'metadata', 'intelligence'];
String accessRightName(ReaderStrings w, String right) => switch (right) {
  'download' => w.adminPermissionsDownload,
  'upload' => w.adminPermissionsUpload,
  'metadata' => w.adminPermissionsMetadata,
  _ => w.adminPermissionsIntelligence,
};
const limitOptions = {
  'dailyRequests': [null, 10, 25, 50, 100],
  'monthlyRequests': [null, 100, 300, 600, 1000],
};
bool validLimits(Json rights) {
  final daily = rights['dailyRequests'] as int?,
      monthly = rights['monthlyRequests'] as int?;
  return daily == null || monthly == null || daily <= monthly;
}

String usageLabel(ReaderStrings w, Json usage) {
  final spent = usage['month'] as int? ?? 0;
  final limit = (usage['limits'] as Json?)?['monthly'];
  return limit == null
      ? w.adminUsageInMonth(spent, spent)
      : w.adminUsageOfLimit(spent, limit);
}

String price(ReaderStrings w, Json cost) {
  final currency = cost['currency'] as String;
  final amount = cost['amount'] as int;
  final shown = amount > 0 && amount < 50
      ? '<0.0001'
      : (amount / 1000000).toStringAsFixed(
          amount > 0 && amount < 10000 ? 4 : 2,
        );
  final said = '${w.figures(shown)} $currency';
  return cost['estimated'] == true ? w.adminUsageAboutPrice(said) : said;
}

class ReaderPermissions extends StatefulWidget {
  const ReaderPermissions(this.api, this.id, this.name, {super.key});
  final Api api;
  final String id, name;
  @override
  State<ReaderPermissions> createState() => _ReaderPermissionsState();
}

class _ReaderPermissionsState extends State<ReaderPermissions> {
  late Future<Json> pending = load();
  Json? draft;
  bool saving = false, dirty = false;
  Retold? failureSaid;
  String? get failure => failureSaid?.call(shownWords);
  Map<String, String> get path => {'id': widget.id};
  Future<Json> load() =>
      widget.api.get(Operation.adminReaderPermissions, path: path);
  void put(String key, Object? value) => setState(() {
    draft![key] = value;
    dirty = true;
  });
  Future<void> save(Operation op, {Json? body, bool exit = false}) async {
    if (saving) return;
    setState(() {
      saving = true;
      failureSaid = null;
    });
    try {
      final result = await holdPage(
        context,
        () => widget.api.get(op, path: path, body: body),
      );
      if (!mounted) return;
      if (exit) {
        leavePage(context);
        return;
      }
      if (op == Operation.useGroupPermissions) {
        draft = null;
        dirty = false;
      }
      pending = Future.value(result);
    } on Object catch (e) {
      failureSaid = (_) => humanError(e);
    } finally {
      if (mounted) setState(() => saving = false);
    }
  }

  Future<void> unlink() async {
    final sure = await ownerDecision(
      context,
      (w) => w.readerUnlinkAsk(widget.name),
      (w) => '${w.readerTold(widget.name)}\n\n${w.readerUnlinkNote}',
      (w) => w.adminUnlink,
      destructive: true,
    );
    if (sure == true && mounted) {
      await save(Operation.unlinkReaderProviderAccount);
    }
  }

  @override
  Widget build(BuildContext context) => Column(
    mainAxisSize: MainAxisSize.min,
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      if (displayOf(context).readerChrome)
        SettingsHeading(
          context.words.adminPermissions,
          leading: circle(context.words.commonClose, Icons.close_rounded, () {
            if (!saving) Navigator.pop(context);
          }),
        )
      else
        Row(
          children: [
            Expanded(
              child: text(
                context.words.adminPermissions,
                22,
                bold: true,
                phone: PhoneText.lead,
              ),
            ),
            IconButton(
              tooltip: context.words.commonClose,
              onPressed: saving ? null : () => Navigator.pop(context),
              icon: const WpGlyph(Icons.close),
            ),
          ],
        ),
      Text(widget.name),
      Pending(
        pending,
        buildControls,
        retry: () => setState(() {
          pending = load();
        }),
      ),
    ],
  );
  Widget buildControls(Json value) {
    final rights = draft ??= {
      ...value['permissions'] as Json? ?? <String, dynamic>{},
    };
    final selected = rights['libraries'] as List?;
    final options = items(value, 'libraries');
    final libraries = <Object?>{...?selected};
    final usage = value['usage'] as Json?;
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        section(context.words.adminPlaceLibraries),
        OwnerToggle(
          title: context.words.adminPermissionsAllLibraries,
          subtitle:
              context.words.clientIncludesNewLibrariesAvailableToThisReader,
          value: selected == null,
          onChanged: (v) =>
              put('libraries', v ? null : options.map((l) => l['id']).toList()),
        ),
        if (selected != null)
          for (final l in options)
            CheckboxListTile(
              contentPadding: EdgeInsets.zero,
              title: Text(l['name'] as String),
              value: libraries.contains(l['id']),
              onChanged: (yes) {
                if (yes == true) {
                  libraries.add(l['id']);
                } else {
                  libraries.remove(l['id']);
                }
                put('libraries', libraries.toList());
              },
            ),
        if (value['librariesAvailable'] == false)
          Text(context.words.clientKavitaCouldNotListTheseLibrariesThe),
        section(context.words.adminPermissionsAllowed),
        for (final right in accessRights)
          if (!displayOf(context).mobile || right != 'intelligence')
            OwnerToggle(
              title: accessRightName(context.words, right),
              value: rights[right] != false,
              onChanged: (v) => put(right, v),
            ),
        section(context.words.adminPermissionsLimits),
        for (final option in limitOptions.entries)
          if (displayOf(context).readerChrome)
            PhoneChoice<String>(
              option.key == 'dailyRequests'
                  ? context.words.adminPermissionsEachDay
                  : context.words.adminPermissionsEachMonth,
              {
                for (final n in <int?>{
                  ...option.value,
                  rights[option.key] as int?,
                })
                  n?.toString() ?? 'none':
                      n?.toString() ?? context.words.clientUntilRemoved,
              },
              rights[option.key]?.toString() ?? 'none',
              (v) => put(option.key, v == 'none' ? null : int.parse(v)),
            )
          else ...[
            Text(
              option.key == 'dailyRequests'
                  ? context.words.adminPermissionsEachDay
                  : context.words.adminPermissionsEachMonth,
            ),
            actions([
              for (final n in <int?>{
                ...option.value,
                rights[option.key] as int?,
              })
                ChoiceChip(
                  selected: rights[option.key] == n,
                  onSelected: (_) => put(option.key, n),
                  label: FitLine(
                    Text(n?.toString() ?? context.words.adminNoLimit),
                  ),
                ),
            ]),
            gap(14),
          ],
        if (usage != null) ...[
          Text(
            [
              if (usage['day'] as int? ?? 0 case final today)
                context.words.adminUsageInDay(today, today),
              usageLabel(context.words, usage),
            ].join(' · '),
          ),
          for (final cost in items(usage, 'costs'))
            Text(price(context.words, cost)),
          if (usage['unpriced'] case final int count when count > 0)
            Text(context.words.adminUsageUnpriced(count, count)),
          if (usage['uncertain'] case final int count when count > 0)
            Text(context.words.adminUsageUnconfirmed(count, count)),
        ],
        if (!validLimits(rights))
          Text(context.words.clientTheDailyLimitCannotExceedTheMonthly),
        Padding(
          padding: const EdgeInsets.symmetric(vertical: 12),
          child: FilledButton(
            style: FilledButton.styleFrom(
              visualDensity: VisualDensity.standard,
              minimumSize: const Size(44, 50),
            ),
            onPressed: dirty && !saving && validLimits(rights)
                ? () => save(
                    Operation.changeAdminReaderPermissions,
                    body: Map.of(rights),
                    exit: true,
                  )
                : null,
            child: Text(context.words.clientSavePermissions),
          ),
        ),
        if (value['oidcLinked'] == true)
          section(context.words.adminColumnSignIn),
        if (value['setBy'] == 'groups')
          Text(context.words.adminManagedByGroups(listText(value['groups']))),
        if (value['setBy'] == 'owner' && value['oidcLinked'] == true)
          actions([
            TextButton(
              onPressed: saving
                  ? null
                  : () => save(Operation.useGroupPermissions),
              child: Text(context.words.clientUseGroupPermissions),
            ),
          ]),
        actions([
          if (value['oidcLinked'] == true)
            TextButton(
              onPressed: saving ? null : unlink,
              child: Text(context.words.adminUnlink),
            ),
        ]),
        if (failure != null) Text(failure!),
      ],
    );
  }
}
