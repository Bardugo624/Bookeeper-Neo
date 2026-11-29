import { P, S, enc, qs, unwrap, type Transport } from './util';

export type Metadata = S['Metadata'];
export type LookupReport = S['LookupReportOut'];
export type SourceStatus = S['SourceStatus'];
export type LookupStats = S['LookupStats'];
export type ProviderStats = S['ProviderStats'];
export type ProviderStatus = S['ProviderStatus'];

export function lookupApi(t: Transport) {
  return {
    async lookupIsbn(isbn: string, opts: { fresh?: boolean } = {}) {
      const q = opts.fresh ? qs({ fresh: true }) : '';
      return unwrap<Metadata>(await t.request('GET', `${P}/lookup/isbn/${enc(isbn)}${q}`));
    },
    async lookupIsbnReport(isbn: string, opts: { fresh?: boolean; partial?: boolean } = {}) {
      const q = opts.fresh || opts.partial ? qs({ fresh: opts.fresh, partial: opts.partial }) : '';
      return unwrap<LookupReport>(
        await t.request('GET', `${P}/lookup/isbn/${enc(isbn)}/report${q}`),
      );
    },
    async lookupStats() {
      return unwrap<LookupStats>(await t.request('GET', `${P}/lookup/stats`));
    },
  };
}
