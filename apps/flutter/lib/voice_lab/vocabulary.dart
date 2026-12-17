// English grammar from VoiceBookmarkTurn. A pause can change punctuation,
// never authorize a different instruction or an unverified acknowledgment.
final _save = RegExp(r'^please,? +add a book ?mark here[.!?]?$');
final _stop = RegExp(
  r"^(?:please,? +)?(?:cancel(?: +that)?|stop|never ?mind|don['’]t +add +a +book ?mark(?: +here)?)[.!?]?$",
);
bool saveRequest(String text) =>
    text.length <= 160 && _save.hasMatch(text.trim().toLowerCase());
bool withdrawal(String text) =>
    text.length <= 160 && _stop.hasMatch(text.trim().toLowerCase());

final _words = RegExp(r"^[a-zA-Z ,.!'’\n\u00a0\u202f\u2013\u2014-]{1,160}$");
const _intro =
    r'(?:(?:done|sure|okay|ok|great|perfect|absolutely|all set|adding it now|got it|alright|there you go) ){0,3}';
const _who = r'(?:i ve |i have |i |we ve |we have )?';
const _mark = r'(?:(?:the|your|a) )?book ?mark';
const _verb = r'(?:saved|added|placed|set|created)';
const _here =
    r'(?: (?:right )?here| for you| at (?:this|your current) (?:spot|place|position|location)| on this page)?';
const _place =
    r'(?:your (?:place|spot|position|reading position)|this (?:spot|place|position))';
final _positive = RegExp(
  '^$_intro(?:$_who$_verb $_mark|$_mark (?:s |is |was |has been )?(?:now )?$_verb|'
  '${_who}bookmarked (?:it|this|this page|$_place)|${_who}saved $_place|'
  '$_place (?:s |is |was |has been )?(?:now )?saved|${_who}saved(?: it)? (?:right )?here)$_here'
  r'$',
);
bool confirmation(String text) =>
    _words.hasMatch(text) &&
    _positive.hasMatch(
      text.toLowerCase().replaceAll(RegExp('[^a-z]+'), ' ').trim(),
    );

// Usage arrives in millionths of a credit. Avoid JS rounding for 64-bit values.
String? creditEstimate(String micros) {
  if (!RegExp(r'^[1-9][0-9]{0,18}$').hasMatch(micros) ||
      (micros.length == 19 && micros.compareTo('9223372036854775807') > 0)) {
    return null;
  }
  final value = micros.padLeft(7, '0');
  final dot = value.length - 6;
  final part = value.substring(dot).replaceFirst(RegExp(r'0+$'), '');
  return value.substring(0, dot) + (part.isEmpty ? '' : '.$part');
}
