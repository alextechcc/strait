# Conditions

Statements whose left side is not a name.

The left of `:` is a pattern ([Data structures](../data/README.md)). A condition is a pattern made only of names that
are already there, and it narrows them together: `lo <= hi: true` leaves only the values
where `lo` is at most `hi`. Nothing is named. It is a condition every value of the struct
meets:

```graph
Span: { lo: Int32, hi: Int32, lo <= hi: true };
s:    Span & { lo: 2, hi: 9 };
```

`Span & { lo: 9, hi: 2 }` is `never`. A field's own set may also mention the other
fields: `Window: { from: Int32 & <= to, to: Int32 };`.

The same check can be named: `Span: { lo: Int32, hi: Int32, type: lo <= hi };` computes it
as the field `type`, which the prelude's rule says is `true` ([Rules](../for/rules.md), "The
default module's rule"). Both refuse the same spans; the named one can also be read.
