enum LentAi {
  nothing,
  plans,
  everything;

  factory LentAi.told({bool? on, bool? byUse}) => switch ((on, byUse)) {
    (false, _) => nothing,
    (_, false) => plans,
    _ => everything,
  };

  bool get any => this != nothing;
  bool get byUse => this == everything;
}
