using System.Globalization;
using System.Text.Json;

namespace ArcGISProAgent.GeoVault;

public enum DataClass { Entity, Number, Date, Coordinate, Geometry, Raster, Path, Metadata, Secret, Unknown }
public sealed record FieldRule(string LocalName, DataClass Classification);
public sealed record TableReleasePolicy(int MinimumRows = 10, int NumericDecimals = 2,
    double MaximumAbsoluteError = 0.01, double MaximumCorrelationChange = 0.01,
    bool AllowNumericRelease = false, bool AllowRelativeDates = false)
{
    public void Validate()
    {
        if (MinimumRows is < 2 or > 10000 || NumericDecimals is < 0 or > 12
            || !double.IsFinite(MaximumAbsoluteError) || MaximumAbsoluteError < 0
            || !double.IsFinite(MaximumCorrelationChange) || MaximumCorrelationChange is < 0 or > 1)
            throw new InvalidDataException("Table release policy rejected.");
    }
}

/// <summary>
/// Local extension helper, NOT a registered MCP tool. Policy and classifications must come
/// from reviewed local configuration. Passing utility tests is not an anonymity guarantee.
/// </summary>
public static class ClassifiedTableSanitizer
{
    public static JsonElement Sanitize(IReadOnlyList<IReadOnlyDictionary<string, JsonElement>> rows,
        IReadOnlyList<FieldRule> fields, TableReleasePolicy policy, TokenVault vault, string datasetScope)
    {
        policy.Validate();
        if (rows.Count < policy.MinimumRows || rows.Count > 10000 || fields.Count is < 1 or > 100
            || fields.Select(f => f.LocalName).Distinct(StringComparer.Ordinal).Count() != fields.Count)
            throw new InvalidDataException("Table release rejected.");
        var numericBefore = new List<double[]>();
        var numericAfter = new List<double[]>();
        var columns = new List<object>();
        foreach (var field in fields)
        {
            // Unknown, geometry, raster, metadata, paths and secrets have NO generic release path.
            if (field.Classification is not (DataClass.Entity or DataClass.Number or DataClass.Date)) continue;
            if (field.Classification == DataClass.Number && !policy.AllowNumericRelease) continue;
            if (field.Classification == DataClass.Date && !policy.AllowRelativeDates) continue;
            if (rows.Any(row => !row.ContainsKey(field.LocalName))) throw new InvalidDataException("Missing classified field.");
            var values = rows.Select(row => row[field.LocalName]).ToArray();
            object[] released;
            switch (field.Classification)
            {
                case DataClass.Entity:
                    if (values.Any(v => v.ValueKind is not (JsonValueKind.String or JsonValueKind.Number)))
                        throw new InvalidDataException("Entity value rejected.");
                    released = values.Select(v => (object)vault.Issue(HandleKind.Entity, v.GetRawText(),
                        JsonSerializer.Serialize(new[] { datasetScope, field.LocalName }))).ToArray();
                    break;
                case DataClass.Number:
                    var original = values.Select(v => v.GetDouble()).ToArray();
                    var transformed = original.Select(v => Math.Round(v, policy.NumericDecimals, MidpointRounding.ToEven)).ToArray();
                    UtilityGuard.ValidateNumbers(original, transformed, policy.MaximumAbsoluteError);
                    numericBefore.Add(original);
                    numericAfter.Add(transformed);
                    released = transformed.Cast<object>().ToArray();
                    break;
                case DataClass.Date:
                    var dates = values.Select(v => DateOnly.ParseExact(v.GetString()!, "yyyy-MM-dd", CultureInfo.InvariantCulture)).ToArray();
                    var origin = dates.Min().DayNumber;
                    released = dates.Select(v => (object)(v.DayNumber - origin)).ToArray();
                    break;
                default: throw new InvalidDataException();
            }
            columns.Add(new { field = vault.Issue(HandleKind.Field, field.LocalName, datasetScope), values = released });
        }
        if (columns.Count == 0) throw new InvalidDataException("No releasable fields for this task.");
        for (var i = 0; i < numericBefore.Count; i++)
            for (var j = i + 1; j < numericBefore.Count; j++)
                UtilityGuard.ValidateCorrelation(numericBefore[i], numericBefore[j], numericAfter[i], numericAfter[j], policy.MaximumCorrelationChange);
        return JsonSerializer.SerializeToElement(new { columns });
    }
}

public static class UtilityGuard
{
    public static void ValidateNumbers(IReadOnlyList<double> original, IReadOnlyList<double> transformed, double maximumAbsoluteError)
    {
        if (!double.IsFinite(maximumAbsoluteError) || maximumAbsoluteError < 0 || original.Count == 0 || original.Count != transformed.Count)
            throw new InvalidDataException("Utility check failed.");
        for (var i = 0; i < original.Count; i++)
            if (!double.IsFinite(original[i]) || !double.IsFinite(transformed[i]) || Math.Abs(original[i] - transformed[i]) > maximumAbsoluteError)
                throw new InvalidDataException("Utility check failed.");
    }

    public static void ValidateCorrelation(IReadOnlyList<double> x, IReadOnlyList<double> y,
        IReadOnlyList<double> releasedX, IReadOnlyList<double> releasedY, double maximumChange)
    {
        if (!double.IsFinite(maximumChange) || maximumChange is < 0 or > 1 || x.Count != releasedX.Count || y.Count != releasedY.Count)
            throw new InvalidDataException("Correlation utility check failed.");
        var original = Correlation(x, y);
        var released = Correlation(releasedX, releasedY);
        if (!double.IsFinite(original) || !double.IsFinite(released) || Math.Abs(original - released) > maximumChange)
            throw new InvalidDataException("Correlation utility check failed.");
    }

    private static double Correlation(IReadOnlyList<double> x, IReadOnlyList<double> y)
    {
        if (x.Count < 2 || x.Count != y.Count || x.Any(v => !double.IsFinite(v)) || y.Any(v => !double.IsFinite(v))) return double.NaN;
        var mx = x.Average(); var my = y.Average();
        double xx = 0, yy = 0, xy = 0;
        for (var i = 0; i < x.Count; i++) { var dx = x[i] - mx; var dy = y[i] - my; xx += dx * dx; yy += dy * dy; xy += dx * dy; }
        return xy / Math.Sqrt(xx * yy);
    }
}
