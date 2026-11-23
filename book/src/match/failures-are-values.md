# Failures are values

How a program says that something went wrong, with a tag ([Sameness and brands](../structs/sameness-and-brands.md)) and a `match`.

There is no special way to fail. Something that can go wrong gives a value that says so,
and whoever uses it matches. Such a value is usually a tag ([Data structures](../data/README.md)):

```graph
tag Odd;
half: { n: Int,
    value: match n % 2 {
        0 => (n / 2).floor,
        _ => Odd,
    },
};
quarter: { of: Int,
    value: match (half & { n: of }).value {
        Odd => Odd,
        h   => (half & { n: h }).value,
    },
};
```

`floor` ([The library](../library/README.md)) gives the whole number at or below `n / 2`, which here is `n / 2`
itself. In the arm `h`, the value is known not to be `Odd`, so it is an `Int`.
