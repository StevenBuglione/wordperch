import 'dart:async';

import 'package:cupertino_ui/cupertino_ui.dart'
    show
        CupertinoDatePicker,
        CupertinoDatePickerMode,
        CupertinoTextThemeData,
        CupertinoTheme,
        CupertinoThemeData;
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../domain/special_day.dart';
import '../../ui/leave_page.dart';
import '../../ui/reader_sheet.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../server/settings_list.dart';
import '../settings/form_sheet.dart' show preferenceInput;
import '../settings/phone_rows.dart';
import 'common.dart';
import 'fixed_sheet.dart';

class SpecialDays extends StatelessWidget {
  const SpecialDays(this.api, {super.key});
  final Api api;

  @override
  Widget build(BuildContext context) => OwnerSection(api, Operation.adminHome, (
    context,
    home,
    page,
  ) {
    final w = context.words;
    if (home['holidays'] is! bool) {
      return SettingsGroup([SettingsLine(w.specialDaysUpdate)]);
    }
    final days = SpecialDay.inOrder([
      for (final date in items(home, 'dates')) SpecialDay.read(date),
    ], DateTime.now());
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        SettingsGroup(indent: ListMeasure.start, footer: w.specialDaysNote, [
          for (final day in days)
            SettingsLine(
              day.title,
              value: _when(context, day),
              detail: day.yearly ? w.specialDaysYearly : null,
              open: () => unawaited(_edit(context, page, day)),
            ),
          SettingsLine(
            w.specialDaysAdd,
            action: true,
            open: () => unawaited(_edit(context, page, null)),
          ),
        ]),
        SettingsGroup(
          indent: ListMeasure.start,
          footer: w.specialDaysHolidaysNote,
          [
            SettingsSwitch(
              w.specialDaysHolidays,
              (on) => unawaited(
                page.send(Operation.updateAdminHome, body: {'holidays': on}),
              ),
              on: home['holidays'] == true,
            ),
          ],
        ),
      ],
    );
  });

  Future<void> _edit(
    BuildContext context,
    OwnerSectionState page,
    SpecialDay? day,
  ) async {
    final changed = await showFixedSheet<bool>(
      context,
      _DaySheet(api, day),
      timing: SheetMotion.form,
    );
    if (changed == true && page.mounted) await page.reload();
  }
}

String _when(BuildContext context, SpecialDay day) {
  final dates = MaterialLocalizations.of(context);
  String said(DateTime at) =>
      day.yearly ? dates.formatShortMonthDay(at) : dates.formatShortDate(at);
  return day.single
      ? said(day.starts)
      : '${dates.formatShortMonthDay(day.starts)} – ${said(day.ends)}';
}

class _DaySheet extends StatefulWidget {
  const _DaySheet(this.api, this.day);
  final Api api;
  final SpecialDay? day;

  @override
  State<_DaySheet> createState() => _DaySheetState();
}

class _DaySheetState extends State<_DaySheet> {
  late final _name = TextEditingController(text: widget.day?.title);
  late SpecialDay _day = widget.day ?? _today();
  late bool _yearly = _day.yearly;
  bool _choosing = false, _busy = false;
  Retold? _problemSaid;
  String? get _problem => _problemSaid?.call(shownWords);

  static SpecialDay _today() {
    final now = DateTime.now();
    final day = DateTime.utc(now.year, now.month, now.day);
    return SpecialDay(id: null, title: '', starts: day, ends: day);
  }

  @override
  void dispose() {
    _name.dispose();
    super.dispose();
  }

  Future<void> _send(Future<void> Function() work) async {
    FocusScope.of(context).unfocus();
    setState(() {
      _busy = true;
      _problemSaid = null;
    });
    try {
      await holdPage(context, work);
      if (mounted) leavePage(context, true);
    } on Object catch (error) {
      if (!mounted) return;
      setState(() {
        _busy = false;
        _problemSaid = (_) => humanError(error);
      });
    }
  }

  void _save() {
    final day = _day.called(_name.text, yearly: _yearly);
    unawaited(
      _send(
        () => switch (day.id) {
          null => widget.api.call(Operation.addAdminHomeDate, body: day.sent),
          final id => widget.api.call(
            Operation.changeAdminHomeDate,
            path: {'id': id},
            body: day.sent,
          ),
        },
      ),
    );
  }

  Future<void> _remove(SpecialDay day) async {
    final sure = await confirm(
      context,
      (w) => w.specialDaysRemove(day.title),
      (w) => w.specialDaysRemoveNote,
      (w) => w.commonRemove,
      destructive: true,
    );
    if (!sure || !mounted) return;
    await _send(
      () =>
          widget.api.call(Operation.removeAdminHomeDate, path: {'id': day.id!}),
    );
  }

  Widget _wheel() => SizedBox(
    height: 184,
    child: CupertinoTheme(
      data: CupertinoThemeData(
        brightness: Tones.of(context) == Tones.paper
            ? Brightness.light
            : Brightness.dark,
        textTheme: CupertinoTextThemeData(
          dateTimePickerTextStyle: type(20, color: Tones.of(context).ink),
        ),
      ),
      child: CupertinoDatePicker(
        mode: CupertinoDatePickerMode.date,
        initialDateTime: DateUtils.dateOnly(
          DateTime(_day.starts.year, _day.starts.month, _day.starts.day),
        ),
        onDateTimeChanged: (at) => setState(() => _day = _day.moved(at)),
      ),
    ),
  );

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final old = widget.day;
    return FixedSheet(
      old == null ? w.specialDaysNew : w.specialDaysChange,
      [
        gap(18),
        PhoneGroup(elevated: true, [
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 20),
            child: TextField(
              controller: _name,
              autofocus: old == null,
              enabled: !_busy,
              textCapitalization: TextCapitalization.sentences,
              textInputAction: TextInputAction.done,
              inputFormatters: [
                LengthLimitingTextInputFormatter(SpecialDay.longest),
              ],
              style: type(17, color: Tones.of(context).ink, tracking: -.12),
              decoration: preferenceInput(context, w.specialDaysName),
              onChanged: (_) => setState(() {}),
            ),
          ),
          PhoneRow(
            w.specialDaysDate,
            value: MaterialLocalizations.of(
              context,
            ).formatShortDate(_day.starts),
            disclosure: false,
            trailing: WpGlyph(
              _choosing ? Icons.expand_less : Icons.expand_more,
            ),
            onTap: () {
              FocusScope.of(context).unfocus();
              setState(() => _choosing = !_choosing);
            },
          ),
          if (_choosing) _wheel(),
          PhoneToggle(
            w.specialDaysYearly,
            _yearly,
            _busy ? null : (on) => setState(() => _yearly = on),
          ),
        ]),
        if (_problem case final said?) SheetProblem(said),
      ],
      busy: _busy,
      main: (
        label: old == null ? w.specialDaysAddShort : w.commonSave,
        run: SpecialDay.named(_name.text) ? _save : null,
      ),
      danger: old == null
          ? null
          : (label: w.commonRemove, run: () => unawaited(_remove(old))),
      second: (
        label: w.commonCancel,
        run: _busy ? null : () => Navigator.pop(context),
      ),
    );
  }
}
