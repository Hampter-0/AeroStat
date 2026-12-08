import Link from 'next/link'
import { ChevronLeft, ChevronRight } from '@/components/icons'
import { pageNumbers } from '@/lib/pagination'

export default function Pagination({ page, lastPage, hrefFor }: { page: number; lastPage: number; hrefFor: (page: number) => string }) {
  let previous = (
    <span className="page-button disabled" aria-hidden="true">
      <ChevronLeft />
    </span>
  )
  if (page > 1) {
    previous = (
      <Link href={hrefFor(page - 1)} className="page-button" aria-label="Previous page">
        <ChevronLeft />
      </Link>
    )
  }

  let next = (
    <span className="page-button disabled" aria-hidden="true">
      <ChevronRight />
    </span>
  )
  if (page < lastPage) {
    next = (
      <Link href={hrefFor(page + 1)} className="page-button" aria-label="Next page">
        <ChevronRight />
      </Link>
    )
  }

  return (
    <nav className="pagination" aria-label="Pages">
      {previous}
      {pageNumbers(page, lastPage).map(function (number, index) {
        if (number === null) {
          return (
            <span className="page-gap" key={'gap-' + index}>
              …
            </span>
          )
        }
        if (number === page) {
          return (
            <span className="page-button current" aria-current="page" key={number}>
              {number}
            </span>
          )
        }
        return (
          <Link href={hrefFor(number)} className="page-button" key={number}>
            {number}
          </Link>
        )
      })}
      {next}
    </nav>
  )
}
