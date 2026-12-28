import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  FilterChip: {
    description:
      'A filter that is set, as one pill that reads as a sentence: "Status is 2xx". A press on it changes the value, its cross, Backspace or Delete takes it away, and the focus goes on to the filter beside it. A value that is cut off says all of itself on hover and focus.',
    props: {
      defaultValuesOpen: "Opens the values when the chip appears: a filter just added asks for its value at once.",
      freeText:
        "Lets what someone types in the search field be the value, for a filter no list can hold, such as text an error message contains: the label of the item that takes it. Enter takes it too.",
      groups:
        "Choices as ready-made searchable list groups, in place of `values`: rows with marks and details and headings with logos, such as `useModelGroups` or `useProviderGroups` build.",
      loading: "Its values are on their way: it says so and opens nothing yet.",
      multiple: "Several values may be chosen.",
      onOperatorChange: "Called with the chosen comparison.",
      onRemove: "Called when the filter is removed.",
      onSelectedChange: "Called with the chosen values.",
      onValuesOpenChange: "Called when the values open or close, so a filter just added can go away when they close without a value.",
      operator: '"is", "is not", "is any of". Leave it out where the property says how it compares: "Slower than 5 s".',
      operators: "The comparisons people can choose, such as “is” and “is not”.",
      property: '"Status"',
      propertyIcon: "The icon of the property the filter applies to.",
      searchable: "Gives the values a search field however few they are; on a phone, where it would fill the screen, only past ten.",
      selected: "The chosen values.",
      value: 'The value, as shown: "2xx", or "2 models". Without one a filter with choices says "any", and one that is only on or off shows its name alone.',
      width: "How wide the searchable list opens: `sm` for providers, `lg` for models with their details.",
      values: "The choices. Up to ten open as a menu, more as a list with a search, grouped by each choice's `group`, such as models by provider.",
    },
  },
} satisfies ComponentDocs;
